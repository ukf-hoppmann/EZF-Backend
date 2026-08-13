//! # CachedFilterManager
//!
//! This module provides filter management and caching functionality for database queries,
//! supporting both cached and non-cached operation modes via feature flags.
//!
//! ## Features
//! - **Filter Parsing:** Decodes and parses filter queries from URIs, supporting multiple base64 encodings.
//! - **Table and PID Extraction:** Retrieves table names and primary IDs from filter URIs.
//! - **Filter State Management:** Maintains filter state, including filter URI, parsed query, and cache (if enabled).
//! - **Caching (optional):** Caches query results per user and function, with support for cache invalidation and event-driven cache clearing.
//! - **Event Handling:** Emits and handles dataset change events to manage cache consistency.
//! - **Singleton Factories:** Provides thread-safe singleton managers for both standard and raw filter queries, ensuring a single filter state per type.
//! - **Integration:** Designed to work with Welds ORM and custom database connectors.
//!
//! ## Key Types
//! - `FilterState<T>`: Core filter state and cache manager, generic over result type `T`.
//! - `DatasetChangedEvent`: Event structure for signaling dataset changes and cache resets.
//! - `SingletonReader<T>` / `SingletonRawReader<T>`: Thread-safe singleton wrappers for filter managers.
//!
//! ## Modules
//! - `cache_factory`: Factory and utility functions for standard filter management and caching.
//! - `raw_cache_factory`: Factory and utility functions for raw filter management and caching.
//!
//! ## Usage
//! - Use `FilterManager<T>` or `FilterRawManager<T>` for managing filter state.
//! - Use `cache_factory` or `raw_cache_factory` to interact with singleton managers, register for events, and retrieve cached or filtered results.
//!
//! ## Feature Flags
//! - `support_cache`: Enables caching and event-driven cache invalidation.
//! - `no_cache_support`: Disables caching, all cache-related functions become no-ops.
//!
//! ## Safety
//! - Singleton managers use `Mutex` for thread safety and implement `Send`/`Sync` as required.
//!
//! ## Dependencies
//! - `base64` for decoding filter queries.
//! - `serde_json` for deserializing filter queries.
//! - `welds` for database row mapping and error handling.
//! - `Common` crate for shared types and helpers.
//!
//! ## Example
//! ```rust
//! use Filtering::CachedFilterManager::cache_factory;
//! use std::sync::OnceLock;
//!
//! static INSTANCE: OnceLock<cache_factory::SingletonReader<MyType>> = OnceLock::new();
//!
//! // Register for dataset change events
//! cache_factory::register_dataset_changed(&INSTANCE, "user1");
//!
//! // Retrieve filtered results (with caching if enabled)
//! let results = cache_factory::get_table_filter_results(
//!     &INSTANCE, "user1", "function1", &mut sql_query, true, filter_uri, &connector
//! ).await?;
//! ```
#[cfg(feature = "support_cache")]
use std::collections::HashMap;
#[cfg(feature = "support_cache")]
use Common::Helper::EventHandling::{ DatasetAction, EventEmitter };
#[cfg(feature = "support_cache")]
use crate::Transformation::Query::CounterFunctions;
use Common::{
    Database::{ Filter::FilterQuery::FilterRoot, UriQueryKey },
    Helper::Functions::DecodeBase64,
    Net::get_url_query_value_by_key,
};

#[cfg(feature = "support_cache")]
const DEFAULT_CACHE_ROW: i64 = 1;

pub(crate) const CREATED_BY_COLUMN: &str = "created_by";
pub(crate) const SELECT_TABLE_PART: &str = "SELECT DISTINCT * FROM {} WHERE {} IN ({})";

#[cfg(feature = "support_cache")]
#[derive(Default, Clone)]
pub(crate) struct DatasetChangedEvent {
    pub(crate) user: String,
    pub(crate) reset_cache: bool,
}

fn parse_filter_query(filter_uri: &str) -> Option<FilterRoot> {
    let filter_key = UriQueryKey::Filter.to_string();
    let encoded = get_url_query_value_by_key(filter_uri, &filter_key)?;
    let decoded = DecodeBase64(&encoded).ok()?;

    serde_json::from_slice::<FilterRoot>(&decoded).ok()
}

fn get_table_name(filter_uri: &str) -> Option<String> {
    get_url_query_value_by_key(filter_uri, &UriQueryKey::Table.to_string())
}

fn get_pid(filter_uri: &str) -> Option<String> {
    get_url_query_value_by_key(filter_uri, &UriQueryKey::PId.to_string())
}

#[cfg(feature = "support_cache")]
fn extract_start_row(filter_query: Option<&FilterRoot>, function: &str) -> Option<i64> {
    let function_code = function.parse::<CounterFunctions>();
    match function_code {
        Ok(code) =>
            match code {
                | CounterFunctions::GetViewProcessValuesByProcessIdRowCount
                | CounterFunctions::GetPatientRowCount => Some(DEFAULT_CACHE_ROW),
            }
        Err(_) =>
            filter_query
                .and_then(|query| query.tablefilterquery.properties.startrow.as_ref())
                .map(|startrow| startrow.minimum.max(DEFAULT_CACHE_ROW)),
    }
}

#[cfg(feature = "support_cache")]
fn has_sorting(filter_query: Option<&FilterRoot>) -> bool {
    filter_query.and_then(|query| query.tablefilterquery.properties.sorting.as_ref()).is_some()
}

#[derive(Default)]
struct FilterState<T> where T: Default + Clone + Sync + Send + 'static {
    filter_uri: String,
    filter_query: Option<FilterRoot>,

    #[cfg(feature = "support_cache")]
    cached_data: HashMap<String, HashMap<(String, i64), (String, Vec<T>)>>, // username, ((function name, pagination row), (filter uri, vector))

    #[cfg(feature = "no_cache_support")]
    phantom: std::marker::PhantomData<T>,

    #[cfg(feature = "support_cache")]
    on_dataset_changed: EventEmitter<DatasetChangedEvent, DatasetAction>,
}

impl<T> FilterState<T> where T: Default + Clone + Sync + Send + 'static {
    fn reset(&mut self) {
        self.filter_uri.clear();
        self.filter_query = None;
    }

    fn build(filter: &str) -> Self {
        let mut manager = Self::default();
        manager.rebuild(filter);
        manager
    }

    fn rebuild(&mut self, filter: &str) -> bool {
        self.reset();
        self.filter_uri.push_str(filter);
        self.filter_query = parse_filter_query(filter);
        self.must_filter(get_table_name(filter))
    }

    fn ensure_current_filter(&mut self, filter_uri: &str) {
        if !filter_uri.is_empty() && self.filter_uri != filter_uri {
            self.rebuild(filter_uri);
        }
    }

    fn must_filter(&self, table_name: Option<String>) -> bool {
        table_name.is_some() || self.filter_query.is_some()
    }

    #[cfg(feature = "support_cache")]
    fn add_data_to_cache(&mut self, user: &str, function: &str, row: i64, data: &[T]) {
        self.cached_data
            .entry(user.to_string())
            .or_default()
            .insert((function.to_string(), row), (self.filter_uri.clone(), data.to_vec()));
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

    #[cfg(feature = "support_cache")]
    fn get_cached_data(&mut self, user: &str, function: &str, filter_uri: &str) -> Option<Vec<T>> {
        self.ensure_current_filter(filter_uri);

        if has_sorting(self.filter_query.as_ref()) {
            self.notify_dataset_changed(user, true);
            return None;
        }

        let row = match extract_start_row(self.filter_query.as_ref(), function) {
            Some(row) => row,
            None => {
                self.notify_dataset_changed(user, true);
                return None;
            }
        };

        let cached = self.cached_data.get(user).and_then(|inner_map|
            inner_map
                .get(&(function.to_string(), row))
                .filter(|(uri, values)| uri.eq_ignore_ascii_case(filter_uri) && !values.is_empty())
                .map(|(_, values)| values.clone())
        );

        match cached {
            Some(_) => cached,
            _ => {
                //self.notify_dataset_changed(user, true);
                None
            }
        }
    }
}

type FilterManager<T> = FilterState<T>;
type FilterRawManager<T> = FilterState<T>;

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
        uri: Option<&str>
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
        let mut manager = singleton.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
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
        let mut manager = singleton.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        manager.register_dataset_changed(user);
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn get_cached_data<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        user: &str,
        function: &str,
        filter_uri: &str
    )
        -> Option<Vec<T>>
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let singleton = get_instance(instance, None);
        let mut manager = singleton.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        manager.get_cached_data(user, function, filter_uri)
    }

    #[allow(unused)]
    #[cfg(feature = "no_cache_support")]
    pub(crate) fn get_cached_data<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        user: &str,
        function: &str,
        filter_uri: &str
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
        filter_uri: &str
    )
        -> bool
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let singleton = get_instance(instance, Some(filter_uri));
        let mut manager = singleton.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        manager.rebuild(filter_uri)
    }

    pub(crate) async fn get_table_filter_results<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        #[cfg(feature = "support_cache")] user: &str,
        #[cfg(feature = "support_cache")] function: &str,
        sql_query: &mut String,
        run_filters: bool,
        filter_uri: &str,
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: TryFrom<Row> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let singleton = get_instance(instance, None);

        let filter_query = {
            let mut manager = singleton.inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());

            manager.ensure_current_filter(filter_uri);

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
        if let Some(row) = super::extract_start_row(filter_query.as_ref(), function) {
            let mut manager = singleton.inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            manager.add_data_to_cache(user, function, row, &data);
        }

        Ok(data)
    }
}

pub(crate) mod raw_cache_factory {
    use super::{ get_pid, get_table_name, FilterRawManager };
    use std::sync::{ Mutex, OnceLock };
    use Common::Database::MsSql::SequentiallyData;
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
        uri: Option<&str>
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
        let mut manager = singleton.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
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
        let mut manager = singleton.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        manager.register_dataset_changed(user);
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn get_cached_data<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        user: &str,
        function: &str,
        filter_uri: &str
    )
        -> Option<Vec<T>>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let singleton = get_instance(instance, None);
        let mut manager = singleton.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        manager.get_cached_data(user, function, filter_uri)
    }

    #[cfg(feature = "no_cache_support")]
    pub(crate) fn get_cached_data<T>(
        _instance: &'static OnceLock<SingletonRawReader<T>>,
        _user: &str,
        _function: &str,
        _filter_uri: &str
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
        filter_uri: &str
    )
        -> bool
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let singleton = get_instance(instance, Some(filter_uri));
        let mut manager = singleton.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        manager.rebuild(filter_uri)
    }

    pub(crate) async fn get_table_filter_raw_results<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        #[cfg(feature = "support_cache")] user: &str,
        #[cfg(feature = "support_cache")] function: &str,
        sql_query: &mut String,
        run_filters: bool,
        filter_uri: &str,
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + Sync + Send + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let singleton = get_instance(instance, None);

        let filter_query = {
            let mut manager = singleton.inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());

            manager.ensure_current_filter(filter_uri);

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

        let data: Vec<T> = results.into_iter().collect();

        #[cfg(feature = "support_cache")]
        if let Some(row) = super::extract_start_row(filter_query.as_ref(), function) {
            let mut manager = singleton.inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            manager.add_data_to_cache(user, function, row, &data);
        }

        Ok(data)
    }
}
