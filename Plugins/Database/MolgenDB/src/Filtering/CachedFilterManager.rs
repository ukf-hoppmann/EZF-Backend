/// Manages filtering and caching of data for queries, including sorting and filtering rules.
///
/// # Fields
/// - `sortColumn`: Optional column name to sort by.
/// - `startRow`: Optional starting row index for pagination.
/// - `endRow`: Optional ending row index for pagination.
/// - `firstNameFilterRule`: Optional filter rule for the first name.
/// - `lastNameFilterRule`: Optional filter rule for the last name.
/// - `cachedData`: Cache mapping row indices to vectors of data objects.
///
/// # Methods
/// - `reset`: Resets all filter and cache fields to their default values.
/// - `build`: Constructs a new `FilterManager` from a URI, extracting filter and sort parameters.
/// - `rebuild`: Updates the filter and sort parameters from a given URI.
/// - `mustFilterd`: Checks if any filtering or sorting is applied.
/// # Example
/// sortcols=first_name+asc&filtercols=[first_name,last_name]&first_name=contains+ka+AND+contains+n&last_name=notblank+OR+contains+Wei&startrow=2&endrow=4
use crate::Transformation::Query::UriFilterTableKey;
use std::collections::HashMap;
use Common::{
    Database::{
        MsSqlWorker::{
            getFilterruleQueryValueByColumn, getSortQueryValueByKey, ColumnFilter, ColumnSort,
        },
        UriQueryKey,
    },
    Helper::Functions::to_static_str,
    Net::getUrlQueryValueByKey,
};
use Entities::Interfaces::IData::IData;

pub(crate) const USER_TABLENAME: &'static str = "users";
pub(crate) const PATIENTS_TABLENAME: &'static str = "patients";

pub(crate) const ID_COLUMN: &'static str = "id";
pub(crate) const PROCESSID_COLUMN: &'static str = "process_id";
pub(crate) const USERNAME_COLUMN: &'static str = "username";
pub(crate) const CREATEDBY_COLUMN: &'static str = "created_by";

#[derive(Default)]
pub(crate) struct FilterManager<T>
where
    T: IData + Default + 'static,
{
    filterUri: String,                                // URI string for the filter
    sortColumn: Option<ColumnSort>,                   // column name with rule of sorting
    startRow: Option<usize>,                          // start row range for pagination
    endRow: Option<usize>,                            // end row range for pagination
    filterRules: Option<Vec<(String, ColumnFilter)>>, // Map of column name to filter rules
    _cachedData: HashMap<String, Vec<Box<T>>>,        // Cache for data objects indexed by row
}

impl<T> FilterManager<T>
where
    T: IData + Default + 'static,
{
    fn reset(&mut self) {
        self.filterUri = String::default();
        self.sortColumn = None;
        self.startRow = None;
        self.endRow = None;
        self.filterRules = None;
        self._cachedData = HashMap::default();
    }

    fn build(filter: &str) -> Self {
        let mut this = FilterManager::<T>::default();
        this.rebuild(filter, None);
        this
    }

    fn rebuild(&mut self, filter: &str, exclude: Option<Vec<UriFilterTableKey>>) -> bool {
        self.reset();
        let statFilter = to_static_str(filter.to_string());
        self.filterUri = statFilter.to_string();

        let tablename = getUrlQueryValueByKey(statFilter, &UriQueryKey::Table.to_string());

        let sortResult =
            getUrlQueryValueByKey(statFilter, &UriFilterTableKey::SORTCOLS.to_string());
        self.sortColumn = match sortResult {
            Some(sortQuery) => getSortQueryValueByKey(&sortQuery),
            None => None,
        };

        self.filterRules =
            getFilterruleQueryValueByColumn(statFilter, &UriFilterTableKey::FILTERCOLS.to_string());

        let startRow = getUrlQueryValueByKey(statFilter, &UriFilterTableKey::STARTROW.to_string());
        if let Some(row) = startRow {
            self.startRow = match row.parse::<usize>() {
                Ok(v) => Some(v),
                Err(_) => None,
            }
        }

        let endRow = getUrlQueryValueByKey(statFilter, &UriFilterTableKey::ENDROW.to_string());
        if let Some(row) = endRow {
            self.endRow = match row.parse::<usize>() {
                Ok(v) => Some(v),
                Err(_) => None,
            }
        }

        if let Some(exVec) = exclude {
            for key in exVec.into_iter() {
                match key {
                    UriFilterTableKey::STARTROW => self.startRow = None,
                    UriFilterTableKey::ENDROW => self.endRow = None,
                    _ => todo!(),
                }
            }
        }

        self.mustFilterd(tablename)
    }

    fn mustFilterd(&self, tablename: Option<String>) -> bool {
        tablename.is_some()
            || self.sortColumn.is_some()
            || self.filterRules.is_some()
            || self.startRow.is_some()
            || self.endRow.is_some()
    }
}

pub(crate) mod CacheFactory {
    use crate::{
        Filtering::CachedFilterManager::FilterManager, Transformation::Query::UriFilterTableKey,
    };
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
        manager.rebuild(filterUri, None);

        let tablename = getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string());
        manager.mustFilterd(tablename)
    }

    pub fn _rebuild<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        filter: &str,
        excludes: Option<Vec<UriFilterTableKey>>,
    ) where
        T: IData + Default + 'static,
    {
        let s = getInstance::<T>(instance, None);
        let mut manager = s.inner.lock().unwrap();
        manager.rebuild(filter, excludes);
    }

    pub async fn getTableFilterResults<T1, T2>(
        instance: &'static OnceLock<SingletonReader<T1>>,
        expressionEnvelope: Option<&String>,
        sqlSelectionHeader: &str,
        filterUri: &'static str,
        excludes: Option<Vec<UriFilterTableKey>>,
        connector: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<T2>>, WeldsError>
    where
        T1: IData + Default + 'static,
        T2: TryFrom<Row>,
        WeldsError: From<<T2 as TryFrom<Row>>::Error>,
    {
        let hasExcludes = excludes.is_some();
        let s = getInstance(instance, None);
        let mut manager = s.inner.lock().unwrap();
        if !filterUri.is_empty() && (excludes.is_some() || (manager.filterUri != filterUri)) {
            manager.rebuild(filterUri, excludes);
        }
        let tablename = getUrlQueryValueByKey(filterUri, &UriQueryKey::Table.to_string());
        if hasExcludes || manager.mustFilterd(tablename) {
            let results = executeTableFilterQuery(
                expressionEnvelope,
                sqlSelectionHeader,
                manager.filterRules.as_ref(),
                manager.sortColumn.as_ref(),
                manager.startRow,
                manager.endRow,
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
