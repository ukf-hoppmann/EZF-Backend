/// Manages cached filtering for database queries, supporting filter parsing, cache management,
/// and event-driven cache invalidation. The `ViewFilterManager` struct encapsulates filter state,
/// cache storage, and (optionally) dataset change event handling. The `CacheFactory` module provides
/// singleton access, cache operations, and filter execution utilities.
///
/// # Features
/// - Supports optional cache via the `support_cache` feature.
/// - Handles filter parsing from URI, including base64 decoding and JSON deserialization.
/// - Provides thread-safe singleton access to filter managers per type.
/// - Emits and handles dataset change events to invalidate caches as needed.
///
/// # Key Components
/// - `ViewFilterManager<T>`: Stores filter state, parsed queries, and cached data per user/row.
/// - `DatasetChangedEvent`: Event structure for cache invalidation notifications.
/// - `CacheFactory`: Module with singleton management, cache access, and query execution functions.
///
/// # Usage
/// - Use `CacheFactory::createFilterManager` to initialize or update a filter manager.
/// - Use `CacheFactory::getCachedData` to retrieve cached results if available.
/// - Use `CacheFactory::getTableFilterResults` to execute filtered queries and update cache.
/// - Register and notify dataset changes to keep cache consistent with data updates.
///
/// # Safety
/// - `ViewFilterManager<T>` is marked as `Send` and `Sync` for safe concurrent access.
/// - Internal cache is protected by a `Mutex`.
///
/// # Type Parameters
/// - `T`: The data type for query results, must implement `TryFrom<Row>`, `Default`, `Clone`, and `'static`.
///
/// # Conditional Compilation
/// - Cache and event features are enabled with the `support_cache` feature.
/// - Fallbacks are provided for builds without cache support.
use base64::{ engine::general_purpose, Engine };
use std::collections::HashMap;
use welds::{ Row, WeldsError, connections::row::MssqlRowWrapper };
#[cfg(feature = "support_cache")]
use Common::Helper::EventHandling::{ DatasetAction, EventEmitter };
use Common::{
    Database::{ Filter::FilterQuery::FilterRoot, MsSql::SequentiallyData, UriQueryKey },
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};

pub(crate) const CREATEDBY_COLUMN: &'static str = "created_by";
pub(crate) const SELECT_TABLE_PART: &'static str = "SELECT DISTINCT * FROM {} WHERE {} IN ({})";

#[cfg(feature = "support_cache")]
#[derive(Default, Clone)]
pub(crate) struct DatasetChangedEvent {
    pub(crate) user: String,
    pub(crate) resetCache: bool,
}

#[derive(Default)]
struct FilterManager<T>
    where
        T: TryFrom<Row> + Default + Clone + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error> {
    filterUri: String, // URI string for the filter
    filterQuery: Option<FilterRoot>, // Deserialized filter query
    _cachedData: HashMap<String, HashMap<i64, (String, Vec<T>)>>, // Cache for data objects indexed by row

    #[cfg(feature = "support_cache")]
    on_dataset_changed: EventEmitter<DatasetChangedEvent, DatasetAction>,
}

unsafe impl<T> Send
    for FilterManager<T>
    where
        T: TryFrom<Row> + Default + Clone + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error> {}

unsafe impl<T> Sync
    for FilterManager<T>
    where
        T: TryFrom<Row> + Default + Clone + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error> {}

impl<T> FilterManager<T>
    where T: TryFrom<Row> + Default + Clone + 'static, WeldsError: From<<T as TryFrom<Row>>::Error>
{
    fn reset(&mut self) {
        self.filterUri = String::default();
        self.filterQuery = None;
    }

    fn build(filter: &str) -> Self {
        let mut this = FilterManager::<T>::default();
        this.rebuild(filter);
        this
    }

    fn rebuild(&mut self, filter: &str) -> bool {
        self.reset();
        let statFilter = to_static_str(filter.to_string());
        self.filterUri = statFilter.to_string();

        let tablename = getUrlQueryValueByKey(statFilter, &UriQueryKey::Table.to_string());
        let inputFilter = getUrlQueryValueByKey(statFilter, &UriQueryKey::Filter.to_string());
        let filterQuery = match inputFilter.as_ref() {
            Some(filterQuery) => {
                let decoded = general_purpose::URL_SAFE_NO_PAD
                    .decode(filterQuery)
                    .or_else(|_| general_purpose::STANDARD_NO_PAD.decode(filterQuery))
                    .or_else(|_| general_purpose::URL_SAFE.decode(filterQuery))
                    .or_else(|_| general_purpose::STANDARD.decode(filterQuery));
                let result = decoded.and_then(|bytes|
                    Ok(String::from_utf8_lossy(&bytes).to_string())
                );
                result.ok()
            }
            None => None,
        };

        if let Some(fq) = filterQuery {
            if
                let Ok(deserialized) = serde_json::from_slice::<FilterRoot>(
                    &fq.to_string().as_bytes()
                )
            {
                self.filterQuery = Some(deserialized);
            }
        }

        self.mustFilterd(tablename)
    }

    fn mustFilterd(&self, tablename: Option<String>) -> bool {
        tablename.is_some() || self.filterQuery.is_some()
    }

    #[cfg(feature = "support_cache")]
    fn notify_dataset_changed(&mut self, user: &str, reset_cache: bool) {
        let actions = self.on_dataset_changed.emit(DatasetChangedEvent {
            user: user.to_string(),
            resetCache: reset_cache,
        });

        for action in actions {
            match action {
                DatasetAction::ClearCache => {
                    if let Some(cache) = self._cachedData.get_mut(user) {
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
            if event.resetCache {
                if event.user.eq(&username) { Some(DatasetAction::ClearCache) } else { None }
            } else {
                None
            }
        });
    }
}

#[derive(Default)]
struct FilterRawManager<T>
    where
        T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
        WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error> {
    filterUri: String, // URI string for the filter
    filterQuery: Option<FilterRoot>, // Deserialized filter query
    _cachedData: HashMap<String, HashMap<i64, (String, Vec<T>)>>, // Cache for data objects indexed by row

    #[cfg(feature = "support_cache")]
    on_dataset_changed: EventEmitter<DatasetChangedEvent, DatasetAction>,
}

unsafe impl<T> Send
    for FilterRawManager<T>
    where
        T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
        WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error> {}
unsafe impl<T> Sync
    for FilterRawManager<T>
    where
        T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
        WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error> {}

impl<T> FilterRawManager<T>
    where
        T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
        WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
{
    fn reset(&mut self) {
        self.filterUri = String::default();
        self.filterQuery = None;
    }

    fn build(filter: &str) -> Self {
        let mut this = FilterRawManager::default();
        this.rebuild(filter);
        this
    }

    fn rebuild(&mut self, filter: &str) -> bool {
        self.reset();
        let statFilter = to_static_str(filter.to_string());
        self.filterUri = statFilter.to_string();

        let tablename = getUrlQueryValueByKey(statFilter, &UriQueryKey::Table.to_string());
        let inputFilter = getUrlQueryValueByKey(statFilter, &UriQueryKey::Filter.to_string());
        let filterQuery = match inputFilter.as_ref() {
            Some(filterQuery) => {
                let decoded = general_purpose::URL_SAFE_NO_PAD
                    .decode(filterQuery)
                    .or_else(|_| general_purpose::STANDARD_NO_PAD.decode(filterQuery))
                    .or_else(|_| general_purpose::URL_SAFE.decode(filterQuery))
                    .or_else(|_| general_purpose::STANDARD.decode(filterQuery));
                let result = decoded.and_then(|bytes|
                    Ok(String::from_utf8_lossy(&bytes).to_string())
                );
                result.ok()
            }
            None => None,
        };

        if let Some(fq) = filterQuery {
            if
                let Ok(deserialized) = serde_json::from_slice::<FilterRoot>(
                    &fq.to_string().as_bytes()
                )
            {
                self.filterQuery = Some(deserialized);
            }
        }

        self.mustFilterd(tablename)
    }

    fn mustFilterd(&self, tablename: Option<String>) -> bool {
        tablename.is_some() || self.filterQuery.is_some()
    }

    #[cfg(feature = "support_cache")]
    fn notify_dataset_changed(&mut self, user: &str, reset_cache: bool) {
        let actions = self.on_dataset_changed.emit(DatasetChangedEvent {
            user: user.to_string(),
            resetCache: reset_cache,
        });

        for action in actions {
            match action {
                DatasetAction::ClearCache => {
                    if let Some(cache) = self._cachedData.get_mut(user) {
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
            if event.resetCache {
                if event.user.eq(&username) { Some(DatasetAction::ClearCache) } else { None }
            } else {
                None
            }
        });
    }
}

pub(crate) mod CacheFactory {
    use crate::Filtering::CachedFilterManager::FilterManager;
    #[cfg(feature = "no_cache_support")]
    use std::sync::{ Mutex, OnceLock };
    #[cfg(feature = "support_cache")]
    use std::{ collections::HashMap, sync::{ Mutex, OnceLock } };
    use welds::{ state::DbState, Client, Row, WeldsError };
    use Common::{
        Database::{ MsSqlWorker::{ executeTableFilterQuery }, UriQueryKey },
        Net::getUrlQueryValueByKey,
    };

    pub(crate) struct SingletonReader<T>
        where
            T: TryFrom<Row> + Default + Clone + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error> {
        inner: Mutex<FilterManager<T>>,
    }

    fn getInstance<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        uri: Option<&str>
    )
        -> &'static SingletonReader<T>
        where
            T: TryFrom<Row> + Default + Clone + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        instance.get_or_init(|| SingletonReader::<T> {
            inner: Mutex::new(FilterManager::<T>::build(uri.unwrap_or_default())),
        })
    }

    #[cfg(feature = "support_cache")]
    fn addDataToCache<T>(this: &mut FilterManager<T>, user: &str, row: i64, data: &Vec<T>)
        where
            T: TryFrom<Row> + Default + Clone + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        this._cachedData
            .entry(user.to_string())
            .or_insert_with(HashMap::new)
            .entry(row)
            .or_insert_with(|| (this.filterUri.clone(), Vec::new()))
            .1.extend(data.clone());
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn notify_dataset_changed<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        user: &str,
        reset: bool
    )
        where
            T: TryFrom<Row> + Default + Clone + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let s = getInstance::<T>(instance, None);
        let mut manager = s.inner.lock().unwrap();
        manager.notify_dataset_changed(user, reset);
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn register_dataset_changed<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        user: &str
    )
        where
            T: TryFrom<Row> + Default + Clone + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let s = getInstance::<T>(instance, None);
        let mut manager = s.inner.lock().unwrap();
        manager.register_dataset_changed(user);
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn getCachedData<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        _user: &str,
        filterUri: &'static str
    )
        -> Option<Vec<T>>
        where
            T: TryFrom<Row> + Default + Clone + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let s = getInstance::<T>(instance, None);
        let mut manager = s.inner.lock().unwrap();
        let mut mustReset = match manager.filterQuery.as_ref() {
            Some(query) => query.tablefilterquery.properties.sorting.is_some(),
            None => false,
        };

        if !mustReset {
            mustReset = match manager.filterQuery.as_ref() {
                Some(query) => query.tablefilterquery.properties.startrow.is_none(),
                None => true,
            };
            if !mustReset {
                if let Some(data) = manager._cachedData.get(_user) {
                    let mut row = manager.filterQuery
                        .as_ref()
                        .unwrap()
                        .tablefilterquery.properties.startrow.as_ref()
                        .unwrap().minimum;
                    if row < 1 {
                        row = 1;
                    }
                    if let Some(cache) = data.get(&row) {
                        mustReset = !(cache.0.eq(filterUri) && !cache.1.is_empty());
                        if !mustReset {
                            return Some(cache.1.clone());
                        }
                    }
                }
            }
        }

        if mustReset {
            manager.notify_dataset_changed(_user, true);
        }

        None
    }

    #[cfg(feature = "no_cache_support")]
    pub(crate) fn getCachedData<T>(
        _instance: &'static OnceLock<SingletonReader<T>>,
        _user: &str,
        _filterUri: &'static str
    )
        -> Option<Vec<T>>
        where
            T: TryFrom<Row> + Default + Clone + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        None
    }

    pub(crate) fn createFilterManager<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        filterUri: &'static str
    )
        -> bool
        where
            T: TryFrom<Row> + Default + Clone + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let s = getInstance::<T>(instance, Some(filterUri));
        let mut manager = s.inner.lock().unwrap();
        manager.rebuild(filterUri);

        let tablename = getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string());
        manager.mustFilterd(tablename)
    }

    pub(crate) async fn getTableFilterResults<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        _user: &str,
        sqlQuery: &mut String,
        runFilters: bool,
        filterUri: &'static str,
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: TryFrom<Row> + Default + Clone + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let s = getInstance(instance, None);
        let mut manager = s.inner.lock().unwrap();
        if !filterUri.is_empty() && manager.filterUri.ne(filterUri) {
            manager.rebuild(filterUri);
        }
        let pId = getUrlQueryValueByKey(filterUri, &UriQueryKey::PId.to_string());
        let tablename = getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string());
        if pId.is_some() || manager.mustFilterd(tablename) {
            let results = executeTableFilterQuery(
                sqlQuery,
                runFilters,
                manager.filterQuery.as_ref(),
                connector
            ).await?;
            let data = results
                .into_iter()
                .map(|row: DbState<T>| row.into_inner())
                .collect();

            #[cfg(feature = "support_cache")]
            if let Some(query) = manager.filterQuery.as_ref() {
                if let Some(startrow) = query.tablefilterquery.properties.startrow.as_ref() {
                    let mut row = startrow.minimum;
                    if row < 1 {
                        row = 1;
                    }
                    addDataToCache(&mut manager, _user, row, &data);
                }
            }
            return Ok(data);
        }

        Err(
            WeldsError::Other(
                anyhow::anyhow!("No correct sort/filter rules defined for the query.")
            )
        )
    }
}

pub(crate) mod RawCacheFactory {
    use crate::Filtering::CachedFilterManager::FilterRawManager;
    #[cfg(feature = "no_cache_support")]
    use std::sync::{ Mutex, OnceLock };
    #[cfg(feature = "support_cache")]
    use std::{ collections::HashMap, sync::{ Mutex, OnceLock } };
    use welds::{ Client, WeldsError, connections::row::MssqlRowWrapper };
    use Common::{
        Database::{ MsSql::SequentiallyData, MsSqlWorker::executeTableFilterRawQuery, UriQueryKey },
        Net::getUrlQueryValueByKey,
    };

    pub(crate) struct SingletonRawReader<T>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error> {
        inner: Mutex<FilterRawManager<T>>,
    }

    fn getInstance<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        uri: Option<&str>
    )
        -> &'static SingletonRawReader<T>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        instance.get_or_init(|| SingletonRawReader::<T> {
            inner: Mutex::new(FilterRawManager::<T>::build(uri.unwrap_or_default())),
        })
    }

    #[cfg(feature = "support_cache")]
    fn addDataToCache<T>(this: &mut FilterRawManager<T>, user: &str, row: i64, data: &Vec<T>)
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        this._cachedData
            .entry(user.to_string())
            .or_insert_with(HashMap::new)
            .entry(row)
            .or_insert_with(|| (this.filterUri.clone(), Vec::new()))
            .1.extend(data.clone());
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn notify_dataset_changed<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        user: &str,
        reset: bool
    )
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let s = getInstance(instance, None);
        let mut manager = s.inner.lock().unwrap();
        manager.notify_dataset_changed(user, reset);
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn register_dataset_changed<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        user: &str
    )
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let s = getInstance(instance, None);
        let mut manager = s.inner.lock().unwrap();
        manager.register_dataset_changed(user);
    }

    #[cfg(feature = "support_cache")]
    pub(crate) fn getCachedData<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        _user: &str,
        filterUri: &'static str
    )
        -> Option<Vec<T>>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let s = getInstance(instance, None);
        let mut manager = s.inner.lock().unwrap();
        let mut mustReset = match manager.filterQuery.as_ref() {
            Some(query) => query.tablefilterquery.properties.sorting.is_some(),
            None => false,
        };

        if !mustReset {
            mustReset = match manager.filterQuery.as_ref() {
                Some(query) => query.tablefilterquery.properties.startrow.is_none(),
                None => true,
            };
            if !mustReset {
                if let Some(data) = manager._cachedData.get(_user) {
                    let mut row = manager.filterQuery
                        .as_ref()
                        .unwrap()
                        .tablefilterquery.properties.startrow.as_ref()
                        .unwrap().minimum;
                    if row < 1 {
                        row = 1;
                    }
                    if let Some(cache) = data.get(&row) {
                        mustReset = !(cache.0.eq(filterUri) && !cache.1.is_empty());
                        if !mustReset {
                            return Some(cache.1.clone());
                        }
                    }
                }
            }
        }

        if mustReset {
            manager.notify_dataset_changed(_user, true);
        }

        None
    }

    #[cfg(feature = "no_cache_support")]
    pub(crate) fn getCachedData<T>(
        _instance: &'static OnceLock<SingletonRawReader<T>>,
        _user: &str,
        _filterUri: &'static str
    )
        -> Option<Vec<T>>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        None
    }

    pub(crate) fn createFilterManager<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        filterUri: &'static str
    )
        -> bool
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let s = getInstance(instance, Some(filterUri));
        let mut manager = s.inner.lock().unwrap();
        manager.rebuild(filterUri);

        let tablename = getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string());
        manager.mustFilterd(tablename)
    }

    pub(crate) async fn getTableFilterRawResults<T>(
        instance: &'static OnceLock<SingletonRawReader<T>>,
        _user: &str,
        sqlQuery: &mut String,
        runFilters: bool,
        filterUri: &'static str,
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: SequentiallyData<MssqlRowWrapper> + Default + Clone + 'static,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let s = getInstance(instance, None);
        let mut manager = s.inner.lock().unwrap();
        if !filterUri.is_empty() && manager.filterUri.ne(filterUri) {
            manager.rebuild(filterUri);
        }
        let pId = getUrlQueryValueByKey(filterUri, &UriQueryKey::PId.to_string());
        let tablename = getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string());
        if pId.is_some() || manager.mustFilterd(tablename) {
            let ref results = executeTableFilterRawQuery(
                sqlQuery,
                runFilters,
                manager.filterQuery.as_ref(),
                connector
            ).await?;
            let data = results
                .into_iter()
                .map(|row: &T| row.clone())
                .collect();

            #[cfg(feature = "support_cache")]
            if let Some(query) = manager.filterQuery.as_ref() {
                if let Some(startrow) = query.tablefilterquery.properties.startrow.as_ref() {
                    let mut row = startrow.minimum;
                    if row < 1 {
                        row = 1;
                    }
                    addDataToCache(&mut manager, _user, row, &data);
                }
            }
            return Ok(data);
        }

        Err(
            WeldsError::Other(
                anyhow::anyhow!("No correct sort/filter rules defined for the query.")
            )
        )
    }
}
