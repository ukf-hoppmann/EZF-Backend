//! # CachedFilterManager
//!
//! This module provides filtering and caching utilities for managing filtered database queries and results.
//!
//! ## Constants
//! - `JOIN_SORTING`: SQL join clause for sorting values.
//! - `USER_TABLENAME`, `PROCESSID_COLUMN`, `USERNAME_COLUMN`, `CREATEDBY_COLUMN`: Common table/column names.
//! - `IN_SELECT_PART`, `SELECT_TABLE_PART`, `SELECT_WITH_TABLE_PART`, `SELECT_EXTENSION_VIEWTABLE_PART`, `SELECT_EXTENSION_VIEWTABLE_WITH_FILTER_PART`, `SELECT_EXTENSION_TABLE_PART`: SQL query templates for various filtering scenarios.
//!
//! ## Structs
//!
//! ### `HashedProcessValueIds`
//! Represents a unique identifier for process value IDs, including patient and demographic information.
//!
//! ### `FilterManager<T>`
//! Generic filter manager for handling filter URIs, deserialized filter queries, and cached data objects.
//! - `filterUri`: The filter URI string.
//! - `filterQuery`: The deserialized filter query object.
//! - `_cachedData`: Cached data objects indexed by row.
//!
//! #### Methods
//! - `reset`: Resets the filter manager state.
//! - `build`: Constructs a new filter manager from a filter string.
//! - `rebuild`: Rebuilds the filter manager state from a filter string.
//! - `mustFilterd`: Determines if filtering is required based on table name or filter query.
//! - `createFilteredViewByProcess`: Asynchronously creates a filtered view by process, populating a form hash with filtered data.
//!
//! ## Module: `CacheFactory`
//! Provides singleton-based caching and management for filter managers.
//!
//! ### Structs
//!
//! #### `SingletonReader<T>`
//! Thread-safe wrapper around a `FilterManager<T>` instance.
//!
//! ### Functions
//! - `getInstance`: Returns a singleton instance of `SingletonReader<T>` for a given filter URI.
//! - `createFilterManager`: Initializes or rebuilds a filter manager for a given filter URI.
//! - `_rebuild`: Rebuilds the filter manager with a new filter string.
//! - `getTableFilterResults`: Asynchronously retrieves filtered table results based on filter and query parameters.
//! - `createFilteredViewByProcess`: Asynchronously creates a filtered view by process using the singleton filter manager.
//!
//! ## Usage
//! This module is intended for use in scenarios where filtered database queries and result caching are required, such as in backend data access layers for applications with complex filtering and sorting requirements.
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
//pub(crate) const PROCESSID_COLUMN: &'static str = "process_id";
pub(crate) const USERNAME_COLUMN: &'static str = "username";
pub(crate) const CREATEDBY_COLUMN: &'static str = "created_by";
pub(crate) const IN_SELECT_PART: &'static str = "SELECT {} FROM {}";
pub(crate) const SELECT_TABLE_PART: &'static str = "SELECT DISTINCT * FROM {} WHERE {} IN ({})";
pub(crate) const SELECT_WITH_TABLE_PART: &'static str = "WITH foundItems AS (
	{}
    {{filtered_table_conditions}}
)";
// pub(crate) const SELECT_EXTENSION_VIEWTABLE_PART: &'static str =
//     "SELECT DISTINCT * FROM processValueIdsByProcessIdResultData WHERE {} IN ({}) AND {} IN ({})";
// pub(crate) const SELECT_EXTENSION_VIEWTABLE_WITH_FILTER_PART: &'static str =
//     "SELECT DISTINCT * FROM processValueIdsByProcessIdResultData WHERE {} IN ({}) AND {} IN ({})\n{{filteredwhereclause}}";
pub(crate) const SELECT_EXTENSION_TABLE_PART: &'static str =
    "SELECT DISTINCT * FROM foundItems {where_command}\n{filteredwhereclause}";

// #[derive(Default, Clone, Hash, Eq, PartialEq)]
// pub struct HashedOrderedProcessValueIds {
//     pub patient_id: String,
//     pub id: String,
//     pub first_name: Option<String>,
//     pub last_name: Option<String>,
//     pub primary_hospital_id: Option<String>,
//     pub date_of_birth: Option<chrono::NaiveDate>,
//     pub sex: Option<String>,
// }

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

    // async fn createFilteredViewByProcess(
    //     &self,
    //     processId: &String,
    //     patientIds: &Vec<String>,
    //     formHash: &mut HashMap<String, HashMap<(String, String), ViewByForm>>,
    //     connector: &dyn Client,
    // ) -> anyhow::Result<(), WeldsError> {
    //     let ref transformedPatientIds = patientIds
    //         .iter()
    //         .map(|x| format!("''{}''", x))
    //         .collect::<Vec<_>>()
    //         .join(",");

    //     let mut sqlExpression =
    //         GetQueryExpression(&QueryType::QueryProcessViewTableResultData.to_string()).unwrap();
    //     let mut vars: HashMap<String, String> = HashMap::new();
    //     vars.insert("PROCID".to_string(), format!("''{}''", processId));
    //     vars.insert(
    //         "PATIENTIDS".to_string(),
    //         format!("({})", transformedPatientIds),
    //     );
    //     sqlExpression = strfmt(&sqlExpression, &vars).unwrap_or_default();

    //     let processViewTableResultData =
    //         fetchDataAsync::<ProcessViewTableResultData>(&sqlExpression, &[], connector).await?;

    //     sqlExpression =
    //         GetQueryExpression(&QueryType::QueryProcessFieldsByFormResultData.to_string()).unwrap();

    //     let processFieldsByFormsResultData = fetchDataAsync::<ProcessFieldsByFormsResultData>(
    //         &sqlExpression,
    //         &[processId],
    //         connector,
    //     )
    //     .await?;

    //     let fields = processFieldsByFormsResultData
    //         .iter()
    //         .map(|x| {
    //             (
    //                 String::from(x.form_id.as_str()),
    //                 Field {
    //                     field_id: Some(x.field_id.clone()),
    //                     field_name: x.field_name.clone(),
    //                     field_abbreviation: Some(x.field_abbreviation.clone()),
    //                     field_label: Some(x.field_label.clone()),
    //                     field_type: x.field_type.clone(),
    //                     field_mandatory: Some(x.field_mandatory),
    //                     field_value: serde_json::Value::Null,
    //                     field_order: Some(x.field_order),
    //                     active: Some(x.active),
    //                     enum_options: None,
    //                     // GKO for compatbility fill enum_values as well
    //                     enum_values: None,
    //                 },
    //             )
    //         })
    //         .collect::<HashSet<(String, Field)>>();

    //     let hashedFields: HashMap<String, Vec<Field>> =
    //         fields
    //             .iter()
    //             .cloned()
    //             .fold(HashMap::new(), |mut acc, (form_id, field)| {
    //                 acc.entry(form_id).or_insert_with(Vec::new).push(field);
    //                 acc
    //             });

    //     for tableView in processViewTableResultData.iter() {
    //         if !formHash.contains_key(&tableView.processValueId) {
    //             formHash.insert(tableView.processValueId.clone(), HashMap::default());
    //         }

    //         let mapKey = (tableView.patientId.clone(), tableView.formId.clone());
    //         let map = formHash.get_mut(&tableView.processValueId).unwrap();
    //         if !map.contains_key(&mapKey) {
    //             let form_id = tableView.formId.clone();
    //             let fields = hashedFields.get(&form_id).unwrap().clone();
    //             map.insert(mapKey.clone(), ViewByForm { form_id, fields });
    //         }

    //         let fieldOption = map.iter_mut().find(|s| s.0.eq(&mapKey));
    //         if let Some(fieldTuple) = fieldOption {
    //             if !tableView.text_field_id.is_empty() {
    //                 let fieldOption = fieldTuple.1.fields.iter_mut().find(|s| {
    //                     (**s)
    //                         .field_id
    //                         .as_ref()
    //                         .unwrap()
    //                         .eq(&tableView.text_field_id)
    //                 });
    //                 if let Some(field) = fieldOption {
    //                     field.field_value =
    //                         serde_json::Value::from(tableView.text_value.as_ref().unwrap().clone());
    //                 }
    //             }
    //             if !tableView.date_field_id.is_empty() {
    //                 let fieldOption = fieldTuple.1.fields.iter_mut().find(|s| {
    //                     (**s)
    //                         .field_id
    //                         .as_ref()
    //                         .unwrap()
    //                         .eq(&tableView.date_field_id)
    //                 });
    //                 if let Some(field) = fieldOption {
    //                     field.field_value = serde_json::Value::from(
    //                         tableView.date_value.as_ref().unwrap().date().to_string(),
    //                     );
    //                 }
    //             }
    //             if !tableView.bool_field_id.is_empty() {
    //                 let fieldOption = fieldTuple.1.fields.iter_mut().find(|s| {
    //                     (**s)
    //                         .field_id
    //                         .as_ref()
    //                         .unwrap()
    //                         .eq(&tableView.bool_field_id)
    //                 });
    //                 if let Some(field) = fieldOption {
    //                     field.field_value = serde_json::Value::from(tableView.bool_value);
    //                 }
    //             }
    //             if !tableView.number_field_id.is_empty() {
    //                 let fieldOption = fieldTuple.1.fields.iter_mut().find(|s| {
    //                     (**s)
    //                         .field_id
    //                         .as_ref()
    //                         .unwrap()
    //                         .eq(&tableView.number_field_id)
    //                 });
    //                 if let Some(field) = fieldOption {
    //                     field.field_value = serde_json::Value::from(tableView.number_value);
    //                 }
    //             }
    //             if !tableView.enum_field_id.is_empty() {
    //                 let fieldOption = fieldTuple.1.fields.iter_mut().find(|s| {
    //                     (**s)
    //                         .field_id
    //                         .as_ref()
    //                         .unwrap()
    //                         .eq(&tableView.enum_field_id)
    //                 });
    //                 if let Some(field) = fieldOption {
    //                     field.field_value =
    //                         serde_json::Value::from(tableView.enum_value.as_ref().unwrap().clone());
    //                 }
    //             }
    //         }
    //     }

    //     Ok(())
    // }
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

    // pub(crate) async fn createFilteredViewByProcess<T>(
    //     instance: &'static OnceLock<SingletonReader<T>>,
    //     processId: &String,
    //     patientIds: &Vec<String>,
    //     formHash: &mut HashMap<String, HashMap<(String, String), ViewByForm>>,
    //     connector: &dyn Client,
    // ) -> anyhow::Result<(), WeldsError>
    // where
    //     T: IData + Default + 'static,
    // {
    //     let s = getInstance(instance, None);
    //     let manager = s.inner.lock().unwrap();
    //     manager
    //         .createFilteredViewByProcess(processId, patientIds, formHash, connector)
    //         .await
    // }
}
