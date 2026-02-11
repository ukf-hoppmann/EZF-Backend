/// Manages cached view filters for database queries, supporting deserialization of filter queries,
/// caching of filtered data, and rebuilding of filter state from URI strings.
///
/// # Type Parameters
/// - `T`: The data type to be managed, which must implement `TryFrom<Row>`, `Default`, and `'static`.
///
/// # Fields
/// - `filterUri`: The URI string representing the current filter.
/// - `filterQuery`: The deserialized filter query, if available.
/// - `_cachedData`: A cache mapping string keys to vectors of boxed data objects.
///
/// # Methods
/// - `reset`: Resets the filter manager to its default state.
/// - `build`: Constructs a new filter manager from a filter string.
/// - `rebuild`: Rebuilds the filter manager's state from a filter string, deserializing the filter query if present.
/// - `mustFilterd`: Determines if filtering is required based on the presence of a table name or filter query.
///
/// # Module: `ViewCacheFactory`
/// Provides singleton management and utility functions for `ViewFilterManager` instances.
///
/// ## Types
/// - `SingletonReader<T>`: A thread-safe wrapper around a `ViewFilterManager<T>`.
///
/// ## Functions
/// - `getInstance`: Retrieves or initializes a singleton instance of `SingletonReader<T>`.
/// - `createFilterManager`: Initializes or rebuilds a filter manager for a given filter URI.
/// - `_rebuild`: Rebuilds the filter manager's state with a new filter string.
/// - `getTableFilterResults`: Asynchronously executes a filtered database query and returns the results, or an error if no valid filter is defined.
///
/// # Usage
/// This module is intended for managing and caching filtered database views, particularly in scenarios
/// where filter definitions are passed via URI strings and may be reused across multiple queries.
use base64::{engine::general_purpose, Engine};
use std::collections::HashMap;
use welds::{Row, WeldsError};
use Common::{
    Database::{Filter::FilterQuery::FilterRoot, UriQueryKey},
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};

pub(crate) const STATIC_COLUMN_LABEL: &'static str = "STATIC";

#[derive(Default)]
pub(crate) struct ViewFilterManager<T>
where
    T: TryFrom<Row> + Default + 'static,
    WeldsError: From<<T as TryFrom<Row>>::Error>,
{
    filterUri: String,                         // URI string for the filter
    filterQuery: Option<FilterRoot>,           // Deserialized filter query
    _cachedData: HashMap<String, Vec<Box<T>>>, // Cache for data objects indexed by row
}

impl<T> ViewFilterManager<T>
where
    T: TryFrom<Row> + Default + 'static,
    WeldsError: From<<T as TryFrom<Row>>::Error>,
{
    fn reset(&mut self) {
        self.filterUri = String::default();
        self.filterQuery = None;
        self._cachedData = HashMap::default();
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
                let result =
                    decoded.and_then(|bytes| Ok(String::from_utf8_lossy(&bytes).to_string()));
                result.ok()
            }
            None => None,
        };

        if let Some(fq) = filterQuery {
            if let Ok(deserialized) =
                serde_json::from_slice::<FilterRoot>(&fq.to_string().as_bytes())
            {
                self.filterQuery = Some(deserialized);
            }
        }

        self.mustFilterd(tablename)
    }

    fn mustFilterd(&self, tablename: Option<String>) -> bool {
        tablename.is_some() || self.filterQuery.is_some()
    }
}

pub(crate) mod ViewCacheFactory {
    use crate::Filtering::CachedViewFilterManager::ViewFilterManager;
    use std::sync::{Mutex, OnceLock};
    use welds::{state::DbState, Client, Row, WeldsError};
    use Common::{
        Database::{MsSqlWorker::executeProcessViewFilterQuery, UriQueryKey},
        Net::getUrlQueryValueByKey,
    };

    pub(crate) struct SingletonReader<T>
    where
        T: TryFrom<Row> + Default + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        pub inner: Mutex<ViewFilterManager<T>>,
    }

    fn getInstance<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        uri: Option<&str>,
    ) -> &'static SingletonReader<T>
    where
        T: TryFrom<Row> + Default + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        instance.get_or_init(|| SingletonReader::<T> {
            inner: Mutex::new(ViewFilterManager::<T>::build(uri.unwrap_or_default())),
        })
    }

    pub(crate) fn createFilterManager<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        filterUri: &'static str,
    ) -> bool
    where
        T: TryFrom<Row> + Default + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        let s = getInstance::<T>(instance, Some(filterUri));
        let mut manager = s.inner.lock().unwrap();
        manager.rebuild(filterUri);

        let tablename = getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string());
        manager.mustFilterd(tablename)
    }

    pub fn _rebuild<T>(instance: &'static OnceLock<SingletonReader<T>>, filter: &str)
    where
        T: TryFrom<Row> + Default + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        let s = getInstance::<T>(instance, None);
        let mut manager = s.inner.lock().unwrap();
        manager.rebuild(filter);
    }

    pub(crate) async fn getTableFilterResults<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        sqlQuery: &mut String,
        runFilters: bool,
        filterUri: &'static str,
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where
        T: TryFrom<Row> + Default + 'static,
        WeldsError: From<<T as TryFrom<Row>>::Error>,
    {
        let s = getInstance(instance, None);
        let mut manager = s.inner.lock().unwrap();
        if !filterUri.is_empty() && (manager.filterUri != filterUri) {
            manager.rebuild(filterUri);
        }
        let pId = getUrlQueryValueByKey(filterUri, &UriQueryKey::PId.to_string());
        let tablename = getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string());
        if pId.is_some() || manager.mustFilterd(tablename) {
            let results = executeProcessViewFilterQuery(
                sqlQuery,
                runFilters,
                manager.filterQuery.as_ref(),
                connector,
            )
            .await?;

            return Ok(results);
        }

        Err(WeldsError::Other(anyhow::anyhow!(
            "No correct sort/filter rules defined for the query."
        )))
    }
}
