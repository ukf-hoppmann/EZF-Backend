/// Manages cached filtering logic for database queries, including filter parsing,
/// query deserialization, and cache management for filtered data objects.
///
/// # Type Parameters
/// - `T`: The data type implementing `IData`, representing the filtered entity.
///
/// # Fields
/// - `filterUri`: The URI string representing the filter.
/// - `filterQuery`: The deserialized filter query, if available.
/// - `_cachedData`: A cache mapping row identifiers to vectors of data objects.
///
/// # Constants
/// Provides SQL query templates and table/column name constants for constructing
/// dynamic queries with filtering and sorting.
///
/// # Methods
/// - `reset`: Resets the filter manager to its default state.
/// - `build`: Constructs a new filter manager from a filter string.
/// - `rebuild`: Rebuilds the filter manager state from a filter string, parsing and deserializing the filter query.
/// - `mustFilterd`: Determines if filtering is required based on the presence of a table name or filter query.
///
/// # Modules
/// ## `CacheFactory`
/// Provides a singleton-based factory for managing instances of `FilterManager`:
/// - `SingletonReader`: Thread-safe wrapper for `FilterManager`.
/// - `getInstance`: Retrieves or initializes a singleton instance.
/// - `createFilterManager`: Initializes or rebuilds a filter manager and checks if filtering is needed.
/// - `_rebuild`: Rebuilds the filter manager state.
/// - `getTableFilterResults`: Asynchronously executes a filtered table query and returns the results.
///
/// # Usage
/// Designed for use in database plugins requiring dynamic, cached filtering of entities,
/// supporting thread-safe access and integration with async database clients.
use base64::{engine::general_purpose, Engine};
use std::collections::HashMap;
use Common::{
    Database::{Filter::FilterQuery::FilterRoot, UriQueryKey},
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};
use Entities::Interfaces::IData::IData;

pub(crate) const JOIN_SORTING: &'static str = "LEFT JOIN @sortedvalues sortedvalues ON 
    sortedvalues.patId = pat.id";

pub(crate) const USER_TABLENAME: &'static str = "users";
pub(crate) const PATIENTS_TABLENAME: &'static str = "patients";

pub(crate) const PROCESSID_COLUMN: &'static str = "process_id";
pub(crate) const USERNAME_COLUMN: &'static str = "username";
pub(crate) const CREATEDBY_COLUMN: &'static str = "created_by";

pub(crate) const IN_SELECT_PART: &'static str = "SELECT {} FROM {}";
pub(crate) const SELECT_TABLE_PART: &'static str = "SELECT DISTINCT * FROM {} WHERE {} IN ({})";

pub(crate) const SELECT_WITH_TABLE_PART: &'static str = "WITH foundItems AS (
	{}
    {{filtered_table_conditions}}
)";
pub(crate) const SELECT_EXTENSION_VIEWTABLE_PART: &'static str =
    "SELECT DISTINCT * FROM processValueIdsByProcessIdResultData WHERE {} IN ({}) AND {} IN ({})";
pub(crate) const SELECT_EXTENSION_VIEWTABLE_WITH_FILTER_PART: &'static str =
    "SELECT DISTINCT * FROM processValueIdsByProcessIdResultData WHERE {} IN ({}) AND {} IN ({})\n{{filteredwhereclause}}";
pub(crate) const SELECT_EXTENSION_TABLE_PART: &'static str =
    "SELECT DISTINCT * FROM foundItems {where_command}\n{filteredwhereclause}";

#[derive(Default)]
pub(crate) struct FilterManager<T>
where
    T: IData + Default + 'static,
{
    filterUri: String,                         // URI string for the filter
    filterQuery: Option<FilterRoot>,           // Deserialized filter query
    _cachedData: HashMap<String, Vec<Box<T>>>, // Cache for data objects indexed by row
}

impl<T> FilterManager<T>
where
    T: IData + Default + 'static,
{
    fn reset(&mut self) {
        self.filterUri = String::default();
        self.filterQuery = None;
        self._cachedData = HashMap::default();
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

pub(crate) mod CacheFactory {
    use crate::Filtering::CachedFilterManager::{FilterManager, JOIN_SORTING};
    use std::sync::{Mutex, OnceLock};
    use welds::{state::DbState, Client, Row, WeldsError};
    use Common::{
        Database::{MsSqlWorker::executeTableFilterQuery, UriQueryKey},
        Net::getUrlQueryValueByKey,
    };
    use Entities::Interfaces::IData::IData;

    pub(crate) struct SingletonReader<T>
    where
        T: IData + Default + 'static,
    {
        /*
         * This field represents the inner
         */
        pub inner: Mutex<FilterManager<T>>,
    }

    /*
     * This function returns the instance
     */
    fn getInstance<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        uri: Option<&str>,
    ) -> &'static SingletonReader<T>
    where
        T: IData + Default + 'static,
    {
        instance.get_or_init(|| SingletonReader::<T> {
            inner: Mutex::new(FilterManager::<T>::build(uri.unwrap_or_default())),
        })
    }

    pub fn createFilterManager<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        filterUri: &'static str,
    ) -> bool
    where
        T: IData + Default + 'static,
    {
        let s = getInstance::<T>(instance, Some(filterUri));
        let mut manager = s.inner.lock().unwrap();
        manager.rebuild(filterUri);

        let tablename = getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string());
        manager.mustFilterd(tablename)
    }

    pub fn _rebuild<T>(instance: &'static OnceLock<SingletonReader<T>>, filter: &str)
    where
        T: IData + Default + 'static,
    {
        let s = getInstance::<T>(instance, None);
        let mut manager = s.inner.lock().unwrap();
        manager.rebuild(filter);
    }

    pub async fn getTableFilterResults<T1, T2>(
        instance: &'static OnceLock<SingletonReader<T1>>,
        expressionEnvelope: Option<&String>,
        sqlSelectionHeader: &str,
        sqlExtension: &str,
        filterUri: &'static str,
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T2>>, WeldsError>
    where
        T1: IData + Default + 'static,
        T2: TryFrom<Row>,
        WeldsError: From<<T2 as TryFrom<Row>>::Error>,
    {
        let s = getInstance(instance, None);
        let mut manager = s.inner.lock().unwrap();
        if !filterUri.is_empty() && (manager.filterUri != filterUri) {
            manager.rebuild(filterUri);
        }
        let pId = getUrlQueryValueByKey(filterUri, &UriQueryKey::PId.to_string());
        let tablename = getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string());
        if pId.is_some() || manager.mustFilterd(tablename) {
            let results = executeTableFilterQuery(
                expressionEnvelope,
                sqlSelectionHeader,
                sqlExtension,
                JOIN_SORTING,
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
