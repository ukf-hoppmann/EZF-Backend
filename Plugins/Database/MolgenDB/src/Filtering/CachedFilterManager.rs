/// Manages cached filtering for database queries, supporting per-user cache and filter deserialization.
///
/// # Features
/// - Optional cache support via the `support_cache` feature.
/// - Handles filter queries encoded in base64 and deserializes them into `FilterRoot`.
/// - Maintains a cache of query results per user and row, keyed by filter URI.
/// - Emits and handles dataset change events to clear or reset cache as needed.
///
/// # Type Parameters
/// - `T`: The data type for query results, must implement `TryFrom<Row>`, `Default`, `Clone`, and `'static`.
///
/// # Fields
/// - `filterUri`: The URI string representing the current filter.
/// - `filterQuery`: The deserialized filter query, if available.
/// - `_cachedData`: The cache of query results, indexed by user and row.
/// - `on_dataset_changed`: (If `support_cache`) Event emitter for dataset change notifications.
///
/// # Methods
/// - `reset`: Resets the filter URI and query.
/// - `build`: Constructs a new manager from a filter string.
/// - `rebuild`: Rebuilds the filter manager with a new filter, decoding and deserializing as needed.
/// - `mustFilterd`: Determines if filtering is required based on table name or filter query.
/// - `notify_dataset_changed`: (If `support_cache`) Notifies listeners of dataset changes and clears cache.
/// - `register_dataset_changed`: (If `support_cache`) Registers a handler for dataset change events.
///
/// # Module: `ViewCacheFactory`
/// Provides singleton management and cache operations for `ViewFilterManager`.
///
/// - `SingletonReader`: Thread-safe wrapper for `ViewFilterManager`.
/// - `getInstance`: Returns or initializes a singleton instance.
/// - `addDataToCache`: (If `support_cache`) Adds data to the cache for a user and row.
/// - `notify_dataset_changed`: (If `support_cache`) Notifies of dataset changes for a user.
/// - `register_dataset_changed`: (If `support_cache`) Registers dataset change event handlers.
/// - `getCachedData`: Retrieves cached data for a user and filter URI, or resets cache if invalid.
/// - `createFilterManager`: Initializes or rebuilds a filter manager for a given filter URI.
/// - `getTableFilterResults`: Executes the filter query and returns results, updating cache if enabled.
///
/// # Safety
/// - Implements `Send` and `Sync` for thread safety, as required for concurrent access.
///
/// # Usage
/// Use this manager to efficiently filter and cache database query results, especially in multi-user environments
/// where filter queries and results may vary per user and session.
use base64::{ engine::general_purpose, Engine };
use std::collections::HashMap;
use welds::{ Row, WeldsError };
#[cfg(feature = "support_cache")]
use Common::Helper::EventHandling::{ DatasetAction, EventEmitter };
use Common::{
    Database::{ Filter::FilterQuery::FilterRoot, UriQueryKey },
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
pub(crate) struct ViewFilterManager<T>
    where
        T: TryFrom<Row> + Default + Clone + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error> {
    filterUri: String, // URI string for the filter
    filterQuery: Option<FilterRoot>, // Deserialized filter query
    _cachedData: HashMap<String, HashMap<i64, (String, Vec<T>)>>, // Cache for data objects indexed by row

    #[cfg(feature = "support_cache")]
    pub(crate) on_dataset_changed: EventEmitter<DatasetChangedEvent, DatasetAction>,
}

unsafe impl<T> Send
    for ViewFilterManager<T>
    where
        T: TryFrom<Row> + Default + Clone + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error> {}

unsafe impl<T> Sync
    for ViewFilterManager<T>
    where
        T: TryFrom<Row> + Default + Clone + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error> {}

impl<T> ViewFilterManager<T>
    where T: TryFrom<Row> + Default + Clone + 'static, WeldsError: From<<T as TryFrom<Row>>::Error>
{
    fn reset(&mut self) {
        self.filterUri = String::default();
        self.filterQuery = None;
    }

    fn build(filter: &str) -> Self {
        let mut this = ViewFilterManager::<T>::default();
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

pub(crate) mod ViewCacheFactory {
    use crate::Filtering::CachedFilterManager::ViewFilterManager;
    #[cfg(feature = "no_cache_support")]
    use std::sync::{ Mutex, OnceLock };
    #[cfg(feature = "support_cache")]
    use std::{ collections::HashMap, sync::{ Mutex, OnceLock } };
    use welds::{ state::DbState, Client, Row, WeldsError };
    use Common::{
        Database::{ MsSqlWorker::executeTableFilterQuery, UriQueryKey },
        Net::getUrlQueryValueByKey,
    };

    pub(crate) struct SingletonReader<T>
        where
            T: TryFrom<Row> + Default + Clone + 'static,
            WeldsError: From<<T as TryFrom<Row>>::Error> {
        pub inner: Mutex<ViewFilterManager<T>>,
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
            inner: Mutex::new(ViewFilterManager::<T>::build(uri.unwrap_or_default())),
        })
    }

    #[cfg(feature = "support_cache")]
    fn addDataToCache<T>(this: &mut ViewFilterManager<T>, user: &str, row: i64, data: &Vec<T>)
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
