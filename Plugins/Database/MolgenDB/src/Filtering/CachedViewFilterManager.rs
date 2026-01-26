/// Manages cached view filters for database queries, supporting filter parsing,
/// caching, and singleton access patterns.
///
/// # Structs
///
/// - `HashedOrderedProcessViewValues`: Represents a unique set of patient-related fields
///   used for hashing and ordering process view values.
/// - `ViewFilterManager<T>`: Handles filter URI parsing, filter query deserialization,
///   and caching of filtered data objects for a generic type `T`.
///
/// # Modules
///
/// - `ViewCacheFactory`: Provides singleton management for `ViewFilterManager` instances,
///   including creation, rebuilding, and asynchronous retrieval of filtered query results.
///
/// # Key Features
///
/// - Decodes and deserializes filter queries from URI parameters.
/// - Maintains a cache of filtered data for efficient repeated access.
/// - Ensures thread-safe singleton access to filter managers using `Mutex` and `OnceLock`.
/// - Integrates with database query execution to apply filters dynamically.
///
/// # Usage
///
/// Use `ViewFilterManager` to manage filter state and cache for a specific data type.
/// Use functions in `ViewCacheFactory` to create or retrieve singleton filter managers,
/// rebuild filters, and fetch filtered query results asynchronously.
///
/// # Example
///
/// ```rust
/// // Creating or updating a filter manager singleton
/// ViewCacheFactory::createFilterManager::<MyType>(&INSTANCE, filter_uri);
///
/// // Fetching filtered results asynchronously
/// let results = ViewCacheFactory::getTableFilterResults::<MyType>(
///     &INSTANCE, &mut sql_query, true, filter_uri, &connector
/// ).await?;
/// ```
use base64::{engine::general_purpose, Engine};
use std::collections::HashMap;
use welds::{Row, WeldsError};
use Common::{
    Database::{Filter::FilterQuery::FilterRoot, UriQueryKey},
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};

#[derive(Default, Clone, Hash, Eq, PartialEq)]
pub struct HashedOrderedProcessViewValues {
    pub patient_id: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub primary_hospital_id: Option<String>,
    pub date_of_birth: Option<chrono::NaiveDate>,
    pub sex: Option<String>,
}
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
        let filter = getUrlQueryValueByKey(statFilter, &UriQueryKey::Filter.to_string());
        let filterQuery = match filter {
            Some(filterQuery) => Some(
                String::from_utf8(
                    general_purpose::URL_SAFE_NO_PAD
                        .decode(&filterQuery)
                        .unwrap_or_default(),
                )
                .unwrap_or_default(),
            ),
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
