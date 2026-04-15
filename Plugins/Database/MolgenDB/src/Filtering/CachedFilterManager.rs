//! # CachedFilterManager
//!
//! This module provides filter management and caching utilities for database queries, supporting both cached and non-cached modes via feature flags.
//!
//! ## Features
//! - `support_cache`: Enables caching of filtered query results per user and row, with event-driven cache invalidation.
//! - `no_cache_support`: Disables caching, providing phantom data for type compatibility.
//!
//! ## Main Components
//!
//! ### Constants
//! - `CREATED_BY_COLUMN`: Name of the column indicating the creator of a record.
//! - `SELECT_TABLE_PART`: SQL template for selecting distinct records from a table with filtering.
//!
//! ### FilterManager<T>
//! Manages filter state and cache for types implementing `TryFrom<Row>`. Provides methods to build, reset, and rebuild filter state, as well as cache management and event handling when caching is enabled.
//!
//! ### FilterRawManager<T>
//! Similar to `FilterManager`, but for types implementing `SequentiallyData<MssqlRowWrapper>`. Used for raw data queries.
//!
//! ### Utility Functions
//! - `parse_filter_query`: Decodes and parses a filter query from a URI.
//! - `get_table_name`, `get_pid`: Extracts table name and PID from a filter URI.
//! - `extract_start_row`, `has_sorting`: Helpers for cache logic, extracting pagination and sorting info from filter queries.
//!
//! ## Submodules
//!
//! ### cache_factory
//! Provides singleton-based access to `FilterManager` instances, cache management, and query execution for filtered data. Includes:
//! - Singleton management for thread-safe access.
//! - Methods to add, retrieve, and invalidate cached data per user.
//! - Methods to register and notify dataset change events.
//! - Asynchronous query execution with optional caching.
//!
//! ### raw_cache_factory
//! Analogous to `cache_factory`, but for raw data queries using `FilterRawManager`. Provides the same singleton, cache, and event management patterns for raw data.
//!
//! ## Event Handling
//! When caching is enabled, dataset changes can trigger cache invalidation via event emitters. Users can register for dataset change notifications and respond to cache reset events.
//!
//! ## Usage
//! - Use `FilterManager` or `FilterRawManager` for managing filter state and cache.
//! - Use the `cache_factory` or `raw_cache_factory` modules for singleton access, cache management, and filtered query execution.
//! - Feature flags control whether caching is enabled or not.
//!
//! ## Safety
//! Singleton wrappers implement `Send` and `Sync` for safe concurrent access.
//!
//! ## Dependencies
//! - `base64` for decoding filter queries.
//! - `welds` for database row and error handling.
//! - `Common` for shared types, event handling, and database utilities.
//!
//! ## Example
//! ```rust
//! // Creating a filter manager and executing a filtered query
//! let filter_uri = "...";
//! let created = cache_factory::create_filter_manager::<MyType>(&INSTANCE, filter_uri);
//! let results = cache_factory::get_table_filter_results::<MyType>(&INSTANCE, "user", &mut sql, true, filter_uri, &connector).await?;
//! ```
use base64::{ engine::general_purpose, Engine };
#[cfg(feature = "support_cache")]
use std::collections::HashMap;
#[cfg(feature = "support_cache")]
use Common::Helper::EventHandling::{ DatasetAction, EventEmitter };
use welds::{ connections::row::MssqlRowWrapper, Row, WeldsError };
use Common::{
    Database::{ Filter::FilterQuery::FilterRoot, MsSql::SequentiallyData, UriQueryKey },
    Net::getUrlQueryValueByKey,
};

pub(crate) const CREATED_BY_COLUMN: &str = "created_by";
pub(crate) const SELECT_TABLE_PART: &str = "SELECT DISTINCT * FROM {} WHERE {} IN ({})";

#[cfg(feature = "support_cache")]
#[derive(Default, Clone)]
pub(crate) struct DatasetChangedEvent {
    pub(crate) user: String,
    pub(crate) reset_cache: bool,
}

fn parse_filter_query(filter_uri: &'static str) -> Option<FilterRoot> {
    let filter_key = UriQueryKey::Filter.to_string();
    let encoded = getUrlQueryValueByKey(filter_uri, &filter_key)?;

    let decoded = [
        &general_purpose::URL_SAFE_NO_PAD,
        &general_purpose::STANDARD_NO_PAD,
        &general_purpose::URL_SAFE,
        &general_purpose::STANDARD,
    ]
        .into_iter()
        .find_map(|engine| engine.decode(&encoded).ok())?;

    serde_json::from_slice::<FilterRoot>(&decoded).ok()
}

fn get_table_name(filter_uri: &'static str) -> Option<String> {
    getUrlQueryValueByKey(filter_uri, &UriQueryKey::Table.to_string())
}

fn get_pid(filter_uri: &'static str) -> Option<String> {
    getUrlQueryValueByKey(filter_uri, &UriQueryKey::PId.to_string())
}

#[cfg(feature = "support_cache")]
fn extract_start_row(filter_query: Option<&FilterRoot>) -> Option<i64> {
    filter_query
        .and_then(|query| query.tablefilterquery.properties.startrow.as_ref())
        .map(|startrow| startrow.minimum.max(1))
}

#[cfg(feature = "support_cache")]
fn has_sorting(filter_query: Option<&FilterRoot>) -> bool {
    filter_query.and_then(|query| query.tablefilterquery.properties.sorting.as_ref()).is_some()
}

#[derive(Default)]
struct FilterManager<T>
    where
        T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error> {
    filter_uri: String,
    filter_query: Option<FilterRoot>,

    #[cfg(feature = "support_cache")]
    cached_data: HashMap<String, HashMap<i64, (String, Vec<T>)>>,
    #[cfg(feature = "no_cache_support")]
    phantom: std::marker::PhantomData<T>,

    #[cfg(feature = "support_cache")]
    on_dataset_changed: EventEmitter<DatasetChangedEvent, DatasetAction>,
}

impl<T> FilterManager<T>
    where
        T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error>
{
    fn reset(&mut self) {
        self.filter_uri.clear();
        self.filter_query = None;
    }

    fn build(filter: &'static str) -> Self {
        let mut manager = Self::default();
        manager.rebuild(filter);
        manager
    }

    fn rebuild(&mut self, filter: &'static str) -> bool {
        self.reset();
        self.filter_uri.push_str(filter);
        self.filter_query = parse_filter_query(filter);

        self.must_filter(get_table_name(filter))
    }

    fn must_filter(&self, table_name: Option<String>) -> bool {
        table_name.is_some() || self.filter_query.is_some()
    }

    #[cfg(feature = "support_cache")]
    fn notify_dataset_changed(&mut self, user: &str, reset_cache: bool) {
        let actions = self.on_dataset_changed.emit(DatasetChangedEvent {
            user: user.to_string(),
            reset_cache,
        });

        for action in actions {
            match action {
                DatasetAction::ClearCache => {
                    if let Some(cache) = self.cached_data.get_mut(user) {
                        cache.clear();
                    }
                }
            }
        }
    }

    #[cfg(feature = "support_cache")]
    fn register_dataset_changed(&mut self, user: &str) {
        let username = user.to_string();
        self.on_dataset_changed.connect(move |event| {
            if event.reset_cache && event.user == username {
                Some(DatasetAction::ClearCache)
            } else {
                None
            }
        });
    }
}

#[derive(Default)]
struct FilterRawManager<T>
    where
        T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
        WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error> {
    filter_uri: String,
    filter_query: Option<FilterRoot>,

    #[cfg(feature = "support_cache")]
    cached_data: HashMap<String, HashMap<i64, (String, Vec<T>)>>,
    #[cfg(feature = "no_cache_support")]
    phantom: std::marker::PhantomData<T>,

    #[cfg(feature = "support_cache")]
    on_dataset_changed: EventEmitter<DatasetChangedEvent, DatasetAction>,
}

impl<T> FilterRawManager<T>
    where
        T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
        WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
{
    fn reset(&mut self) {
        self.filter_uri.clear();
        self.filter_query = None;
    }

    fn build(filter: &'static str) -> Self {
        let mut manager = Self::default();
        manager.rebuild(filter);
        manager
    }

    fn rebuild(&mut self, filter: &'static str) -> bool {
        self.reset();
        self.filter_uri.push_str(filter);
        self.filter_query = parse_filter_query(filter);

        self.must_filter(get_table_name(filter))
    }

    fn must_filter(&self, table_name: Option<String>) -> bool {
        table_name.is_some() || self.filter_query.is_some()
    }

    #[cfg(feature = "support_cache")]
    fn notify_dataset_changed(&mut self, user: &str, reset_cache: bool) {
        let actions = self.on_dataset_changed.emit(DatasetChangedEvent {
            user: user.to_string(),
            reset_cache,
        });

        for action in actions {
            match action {
                DatasetAction::ClearCache => {
                    if let Some(cache) = self.cached_data.get_mut(user) {
                        cache.clear();
                    }
                }
            }
        }
    }

    #[cfg(feature = "support_cache")]
    fn register_dataset_changed(&mut self, user: &str) {
        let username = user.to_string();
        self.on_dataset_changed.connect(move |event| {
            if event.reset_cache && event.user == username {
                Some(DatasetAction::ClearCache)
            } else {
                None
            }
        });
    }
}

pub(crate) mod cache_factory {
    use super::{ get_pid, get_table_name, FilterManager };
    use std::sync::{ Mutex, OnceLock };
    use welds::{ state::DbState, Client, Row, WeldsError };

    pub(crate) struct SingletonReader<T>
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error> {
        inner: Mutex<FilterManager<T>>,
    }

    unsafe impl<T> Send
        for SingletonReader<T>
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error> {}

    unsafe impl<T> Sync
        for SingletonReader<T>
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error> {}

    fn get_instance<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        uri: Option<&'static str>
    )
        -> &'static SingletonReader<T>
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        instance.get_or_init(|| SingletonReader {
            inner: Mutex::new(FilterManager::build(uri.unwrap_or_default())),
        })
    }

    #[cfg(feature = "support_cache")]
    fn add_data_to_cache<T>(manager: &mut FilterManager<T>, user: &str, row: i64, data: &[T])
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        manager.cached_data
            .entry(user.to_string())
            .or_insert_with(std::collections::HashMap::new)
            .insert(row, (manager.filter_uri.clone(), data.to_vec()));
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn notify_dataset_changed<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        user: &str,
        reset: bool
    )
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let singleton = get_instance(instance, None);
        let mut manager = singleton.inner.lock().unwrap();
        manager.notify_dataset_changed(user, reset);
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn register_dataset_changed<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        user: &str
    )
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let singleton = get_instance(instance, None);
        let mut manager = singleton.inner.lock().unwrap();
        manager.register_dataset_changed(user);
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn get_cached_data<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        user: &str,
        filter_uri: &'static str
    )
        -> Option<Vec<T>>
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let singleton = get_instance(instance, None);
        let mut manager = singleton.inner.lock().unwrap();

        if super::has_sorting(manager.filter_query.as_ref()) {
            manager.notify_dataset_changed(user, true);
            return None;
        }

        let row = match super::extract_start_row(manager.filter_query.as_ref()) {
            Some(row) => row,
            None => {
                manager.notify_dataset_changed(user, true);
                return None;
            }
        };

        let cached = manager.cached_data.get(user).and_then(|rows| rows.get(&row));

        match cached {
            Some((cached_uri, data)) if cached_uri == filter_uri && !data.is_empty() => {
                Some(data.clone())
            }
            _ => {
                manager.notify_dataset_changed(user, true);
                None
            }
        }
    }

    #[cfg(feature = "no_cache_support")]
    pub(crate) fn get_cached_data<T>(
        _instance: &'static OnceLock<SingletonReader<T>>,
        _user: &str,
        _filter_uri: &'static str
    )
        -> Option<Vec<T>>
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        None
    }

    pub(crate) fn create_filter_manager<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        filter_uri: &'static str
    )
        -> bool
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let singleton = get_instance(instance, Some(filter_uri));
        let mut manager = singleton.inner.lock().unwrap();
        manager.rebuild(filter_uri)
    }

    pub(crate) async fn get_table_filter_results<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        #[cfg(feature = "support_cache")] user: &str,
        sql_query: &mut String,
        run_filters: bool,
        filter_uri: &'static str,
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let singleton = get_instance(instance, None);

        let filter_query = {
            let mut manager = singleton.inner.lock().unwrap();

            if !filter_uri.is_empty() && manager.filter_uri != filter_uri {
                manager.rebuild(filter_uri);
            }

            let pid = get_pid(filter_uri);
            let table_name = get_table_name(filter_uri);

            if pid.is_none() && !manager.must_filter(table_name) {
                return Err(
                    WeldsError::Other(
                        anyhow::anyhow!("No correct sort/filter rules defined for the query.")
                    )
                );
            }

            manager.filter_query.clone()
        };

        let results = Common::Database::MsSqlWorker::executeTableFilterQuery(
            sql_query,
            run_filters,
            filter_query.as_ref(),
            connector
        ).await?;

        let data: Vec<T> = results
            .into_iter()
            .map(|row: DbState<T>| row.into_inner())
            .collect();

        #[cfg(feature = "support_cache")]
        if let Some(row) = super::extract_start_row(filter_query.as_ref()) {
            let mut manager = singleton.inner.lock().unwrap();
            add_data_to_cache(&mut manager, user, row, &data);
        }

        Ok(data)
    }
}

pub(crate) mod raw_cache_factory {
    use super::{ get_pid, get_table_name, FilterRawManager };

    #[cfg(feature = "support_cache")]
    use std::collections::HashMap;
    use std::sync::{ Mutex, OnceLock };

    use Common::Database::{ MsSql::SequentiallyData };
    use welds::{ connections::row::MssqlRowWrapper, Client, WeldsError };

    pub(crate) struct SingletonRawReader<T>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error> {
        inner: Mutex<FilterRawManager<T>>,
    }

    unsafe impl<T> Send
        for SingletonRawReader<T>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error> {}

    unsafe impl<T> Sync
        for SingletonRawReader<T>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error> {}

    fn get_instance<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        uri: Option<&'static str>
    )
        -> &'static SingletonRawReader<T>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        instance.get_or_init(|| SingletonRawReader {
            inner: Mutex::new(FilterRawManager::build(uri.unwrap_or_default())),
        })
    }

    #[cfg(feature = "support_cache")]
    fn add_data_to_cache<T>(manager: &mut FilterRawManager<T>, user: &str, row: i64, data: &[T])
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        manager.cached_data
            .entry(user.to_string())
            .or_insert_with(HashMap::new)
            .insert(row, (manager.filter_uri.clone(), data.to_vec()));
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn notify_dataset_changed<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        user: &str,
        reset: bool
    )
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let singleton = get_instance(instance, None);
        let mut manager = singleton.inner.lock().unwrap();
        manager.notify_dataset_changed(user, reset);
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn register_dataset_changed<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        user: &str
    )
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let singleton = get_instance(instance, None);
        let mut manager = singleton.inner.lock().unwrap();
        manager.register_dataset_changed(user);
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn get_cached_data<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        user: &str,
        filter_uri: &'static str
    )
        -> Option<Vec<T>>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let singleton = get_instance(instance, None);
        let mut manager = singleton.inner.lock().unwrap();

        if super::has_sorting(manager.filter_query.as_ref()) {
            manager.notify_dataset_changed(user, true);
            return None;
        }

        let row = match super::extract_start_row(manager.filter_query.as_ref()) {
            Some(row) => row,
            None => {
                manager.notify_dataset_changed(user, true);
                return None;
            }
        };

        let cached = manager.cached_data.get(user).and_then(|rows| rows.get(&row));

        match cached {
            Some((cached_uri, data)) if cached_uri == filter_uri && !data.is_empty() => {
                Some(data.clone())
            }
            _ => {
                manager.notify_dataset_changed(user, true);
                None
            }
        }
    }

    #[cfg(feature = "no_cache_support")]
    pub(crate) fn get_cached_data<T>(
        _instance: &'static OnceLock<SingletonRawReader<T>>,
        _user: &str,
        _filter_uri: &'static str
    )
        -> Option<Vec<T>>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        None
    }

    pub(crate) fn create_filter_manager<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        filter_uri: &'static str
    )
        -> bool
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let singleton = get_instance(instance, Some(filter_uri));
        let mut manager = singleton.inner.lock().unwrap();
        manager.rebuild(filter_uri)
    }

    pub(crate) async fn get_table_filter_raw_results<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        #[cfg(feature = "support_cache")] user: &str,
        sql_query: &mut String,
        run_filters: bool,
        filter_uri: &'static str,
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let singleton = get_instance(instance, None);

        let filter_query = {
            let mut manager = singleton.inner.lock().unwrap();

            if !filter_uri.is_empty() && manager.filter_uri != filter_uri {
                manager.rebuild(filter_uri);
            }

            let pid = get_pid(filter_uri);
            let table_name = get_table_name(filter_uri);

            if pid.is_none() && !manager.must_filter(table_name) {
                return Err(
                    WeldsError::Other(
                        anyhow::anyhow!("No correct sort/filter rules defined for the query.")
                    )
                );
            }

            manager.filter_query.clone()
        };

        let results = Common::Database::MsSqlWorker::executeTableFilterRawQuery(
            sql_query,
            run_filters,
            filter_query.as_ref(),
            connector
        ).await?;

        let data = results
            .into_iter()
            .map(|row: T| row.clone())
            .collect::<Vec<T>>();

        #[cfg(feature = "support_cache")]
        if let Some(row) = super::extract_start_row(filter_query.as_ref()) {
            let mut manager = singleton.inner.lock().unwrap();
            add_data_to_cache(&mut manager, user, row, &data);
        }

        Ok(data)
    }
}
