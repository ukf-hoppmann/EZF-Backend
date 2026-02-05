/// `FilterManager` is a generic struct responsible for managing filter queries and caching filtered data.
/// It is parameterized over a type `T` that implements the `IData` trait, and provides methods to build,
/// rebuild, and reset filter state based on a filter URI. The struct maintains an internal cache of filtered
/// data and the deserialized filter query.
///
/// # Fields
/// - `filterUri`: The URI string representing the filter.
/// - `filterQuery`: An optional deserialized filter query (`FilterRoot`).
/// - `_cachedData`: A cache mapping string keys to vectors of boxed data objects.
///
/// # Methods
/// - `reset`: Resets the filter manager to its default state.
/// - `build`: Constructs a new `FilterManager` from a filter string.
/// - `rebuild`: Rebuilds the filter manager's state from a filter string, decoding and deserializing the filter query.
/// - `mustFilterd`: Determines if filtering is required based on the presence of a table name or filter query.
///
/// ---
///
/// `CacheFactory` is a module providing singleton management and utility functions for `FilterManager` instances.
/// It includes thread-safe singleton access, filter manager creation, and asynchronous retrieval of filtered
/// database results.
///
/// # Types
/// - `SingletonReader<T>`: A thread-safe wrapper around a `FilterManager<T>`, using a `Mutex`.
///
/// # Functions
/// - `getInstance`: Returns a singleton instance of `SingletonReader<T>`, initializing it if necessary.
/// - `createFilterManager`: Initializes or rebuilds a singleton filter manager with a given filter URI.
/// - `_rebuild`: Rebuilds the filter manager's state with a new filter string.
/// - `getTableFilterResults`: Asynchronously retrieves filtered database results using the current filter state,
///   returning a vector of deserialized database states or an error if no valid filter is defined.
///
/// # Constants
/// Several SQL query string constants are defined for use in building dynamic queries, such as `JOIN_SORTING`,
/// `USER_TABLENAME`, `USERNAME_COLUMN`, `CREATEDBY_COLUMN`, `IN_SELECT_PART`, `SELECT_TABLE_PART`,
/// `SELECT_WITH_TABLE_PART`, and `SELECT_EXTENSION_TABLE_PART`.
use base64::{engine::general_purpose, Engine};
use std::collections::HashMap;
use Common::{
    Database::{Filter::FilterQuery::FilterRoot, UriQueryKey},
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};
use Entities::Interfaces::IData::IData;

pub(crate) const JOIN_SORTING: &'static str = "INNER JOIN @sortedvalues sortedvalues ON 
    sortedvalues.patId = pat.id
    AND sortedvalues.form_value_id = formvalues.id";
pub(crate) const USER_TABLENAME: &'static str = "users";
pub(crate) const USERNAME_COLUMN: &'static str = "username";
pub(crate) const CREATEDBY_COLUMN: &'static str = "created_by";
pub(crate) const IN_SELECT_PART: &'static str = "SELECT {} FROM {}";
pub(crate) const SELECT_TABLE_PART: &'static str = "SELECT DISTINCT * FROM {} WHERE {} IN ({})";
pub(crate) const SELECT_WITH_TABLE_PART: &'static str = "WITH foundItems AS (
	{}
    {{filtered_table_conditions}}
)";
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
        Database::{FilterFunctionKey, MsSqlWorker::executeTableFilterQuery, UriQueryKey},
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

    pub(crate) fn createFilterManager<T>(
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

    pub(crate) async fn getTableFilterResults<T1, T2>(
        instance: &'static OnceLock<SingletonReader<T1>>,
        expressionEnvelope: Option<&String>,
        sqlSelectionHeader: &str,
        sqlExtension: &str,
        filterUri: &'static str,
        blankConditions: &mut Vec<(String, Option<FilterFunctionKey>)>,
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
                blankConditions,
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
