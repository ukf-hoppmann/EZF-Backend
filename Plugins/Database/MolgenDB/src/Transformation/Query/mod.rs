//! This module provides various query-related utilities and functions for interacting with forms and processes
//! in the MolgenDB database. It includes submodules for specific query types, helper enums, and functions for
//! recursively retrieving child forms, error checking, and parsing query parameters.
//!
//! # Modules
//! - `DBExport`: Handles database export queries.
//! - `Entities`: Contains core data entities and repositories.
//! - `FormFieldsByFormId`: Queries form fields by form ID.
//! - `FormListByProcessId`: Retrieves form lists by process ID.
//! - `Patientlist`: Queries patient lists.
//! - `PatientRowCount`: Retrieves patient row counts.
//! - `ProcessListByPatientId`: Gets process lists by patient ID.
//! - `ProcessListTemplate`: Handles process list templates.
//! - `RecursiveFormFieldsByFormId`: Recursively queries form fields by form ID.
//! - `UserGroups`: Handles user group queries.
//! - `ViewProcessValuesByProcessId`: Views process values by process ID.
//! - `ViewProcessValuesByProcessIdRowCount`: Gets row counts for process values by process ID.
//!
//! # Enums
//! - `CounterFunctions`: Enumerates counter functions for row counting.
//! - `UriFilterTableKey`: Enumerates URI filter table keys for sorting, filtering, and pagination.
//! - `ChildFormPivotId`: Represents a pivot identifier for child forms, either by form or field ID.
//!
//! # Constants
//! - `STATIC_COLUMN_LABEL`: Label for static columns.
//!
//! # Functions
//! - `parse_bool_flag`: Parses a string as a boolean flag.
//! - `row_not_found`: Returns a `WeldsError` indicating a row was not found.
//! - `query_expression`: Retrieves a query expression string for a given `QueryType`.
//! - `value_ids_are_equal`: Compares two optional string value IDs for equality.
//! - `form_has_self_reference`: Checks if a form references itself.
//! - `has_errors`: Determines if there are errors in the parent/child form relationship.
//! - `build_recursive_child_form`: Builds a recursive child form asynchronously.
//! - `get_process_child_forms`: Retrieves child forms for a process asynchronously.
//! - `get_template_child_forms`: Retrieves template child forms asynchronously.
//! - `get_child_forms_recursively`: Recursively retrieves child forms based on provided parameters.
//! - `HasErrors`: Compatibility wrapper for `has_errors` with PascalCase naming.
//! - `GetChildFormsRecursivly`: Compatibility wrapper for `get_child_forms_recursively` with PascalCase naming.
//!
//! # Usage
//! This module is intended for internal use within the MolgenDB transformation/query layer and provides
//! both low-level and high-level utilities for querying and processing form and process data.
pub(crate) mod DBExport;
pub(crate) mod Entities;
pub(crate) mod FormFieldsByFormId;
pub(crate) mod FormListByProcessId;
pub(crate) mod Patientlist;
pub(crate) mod PatientRowCount;
pub(crate) mod ProcessListByPatientId;
pub(crate) mod ProcessListTemplate;
pub(crate) mod RecursiveFormFieldsByFormId;
pub(crate) mod UserGroups;
pub(crate) mod ViewProcessValuesByProcessId;
pub(crate) mod ViewProcessValuesByProcessIdRowCount;
pub(crate) mod FieldExtensionByIds;

use ::Entities::{
    Data::{ FieldCore::FieldOption, FormCore::Form },
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;
use serde_json::Value;
use welds::{ state::DbState, Client, WeldsError };
use crate::{
    DataAccess::SqlAssets::get_query_expression,
    InternalData::{
        Scheme::{ ChildFormValueResultData, FormIdResultData, InitialCreatedAtResultData },
        process::DBProcess,
    },
    Transformation::Query::RecursiveFormFieldsByFormId::create_recursive_form_fields_by_form_id,
};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum CounterFunctions {
    GetViewProcessValuesByProcessIdRowCount = 0x1,
    GetPatientRowCount = 0x2,
}

crate::impl_enum_display_from_str!(CounterFunctions {
    GetViewProcessValuesByProcessIdRowCount,
    GetPatientRowCount,
});

// #[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
// pub enum UriFilterTableKey {
//     SORTCOLS = 0x1,
//     FILTERCOLS = 0x2,
//     STARTROW = 0x3,
//     ENDROW = 0x4,
// }

// crate::impl_enum_display_from_str!(UriFilterTableKey {
//     SORTCOLS,
//     FILTERCOLS,
//     STARTROW,
//     ENDROW,
// });

pub(crate) struct FormFieldRequest {
    recursion_pattern: String,
    process_value_id: String,
    process_id: String,
    form_id: String,
    include_inactives: bool,
    form_list_query: String,
    field_list_query: String,
}

pub(crate) struct ProcessContext {
    patient_id: String,
    process_id: String,
    form_value_id: Option<String>,
}

impl ProcessContext {
    pub(crate) fn has_process_value(&self, process_value_id: &str) -> bool {
        self.patient_id != "*" && process_value_id != "*"
    }
}

pub(crate) enum ChildFormPivotId<'a> {
    FormId(&'a str),
    FieldId(&'a str),
}

impl<'a> ChildFormPivotId<'a> {
    pub(crate) fn as_str(&self) -> &'a str {
        match self {
            Self::FormId(id) | Self::FieldId(id) => id,
        }
    }
}

pub(crate) const STATIC_COLUMN_LABEL: &str = "STATIC";

pub(crate) fn parse_bool_flag(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case("true")
}

pub(crate) fn row_not_found() -> WeldsError {
    WeldsError::RowNowFound
}

pub(crate) fn type_not_found() -> WeldsError {
    WeldsError::ActionCanceled
}

fn value_ids_are_equal(left: &Option<String>, right: &Option<String>) -> bool {
    match (left.as_deref(), right.as_deref()) {
        (Some(left), Some(right)) => left == right,
        (None, None) => true,
        _ => false,
    }
}

fn form_has_self_reference(form: &Form) -> bool {
    match (form.parent_form_value_id.as_deref(), form.child_form_value_id.as_deref()) {
        (Some(parent_value_id), Some(child_value_id)) => parent_value_id == child_value_id,
        _ => false,
    }
}

pub(crate) async fn load_unique_field_values(
    form_id: &str,
    field_id: &str,
    field_options: Option<&Vec<FieldOption>>,
    connector: &dyn Client
) -> Result<Option<Vec<(String, Value)>>, WeldsError> {
    let unique_field_option = match field_options {
        Some(options) => {
            let option_name = crate::InternalData::KindOfOptionType::UNIQUE_FIELDVALUE
                .to_string()
                .to_lowercase();
            let found_unique_field_option = options.iter().find(|s| { s.option.eq(&option_name) });
            match found_unique_field_option {
                Some(field_option) => Some(&field_option.option),
                None => None,
            }
        }
        None => None,
    };

    let result = if let Some(unique_field_option_name) = unique_field_option {
        let expression = get_query_expression(QueryType::QueryUniqueValuesOptionResultData)?;
        Entities::UniqueFieldValues::GetUniqueFieldValues(
            &expression,
            &form_id.to_string(),
            &field_id.to_string(),
            unique_field_option_name,
            connector
        ).await?
    } else {
        None
    };

    Ok(result)
}

pub(crate) async fn get_initial_created_timestamp(
    expression: &str,
    value_id: &str,
    connector: &dyn Client
) -> anyhow::Result<Option<Value>, WeldsError> {
    let result = fetchDataAsync::<InitialCreatedAtResultData>(
        &expression,
        &[&value_id.to_string()],
        connector
    ).await?;
    if !result.is_empty() {
        let v = result
            .into_iter()
            .map(|f| { f.initialCreatedAt })
            .collect::<Vec<chrono::NaiveDateTime>>();
        let res = match v.into_iter().min().as_ref() {
            Some(timestamp) =>
                Some(
                    Value::from(
                        timestamp.format(Common::Database::DATABASE_TIMESTAMP_FORMAT).to_string()
                    )
                ),
            None => None,
        };
        return Ok(res);
    }

    Ok(None)
}

pub(crate) fn has_errors(parent_form: Option<&Form>, childs: &[Form], form_value_id: &str) -> bool {
    if childs.is_empty() {
        return true;
    }

    if childs.iter().any(form_has_self_reference) {
        return true;
    }

    let Some(parent) = parent_form else {
        return false;
    };

    if let Some(parent_child_form_value_id) = parent.child_form_value_id.as_deref() {
        if form_value_id != parent_child_form_value_id {
            return true;
        }
    }

    !value_ids_are_equal(&parent.parent_form_value_id, &parent.child_form_value_id) &&
        form_has_self_reference(parent)
}

async fn build_recursive_child_form(
    username: &str,
    processes: &[DbState<DBProcess>],
    params: String,
    connector: &dyn Client
) -> Result<Option<Form>, WeldsError> {
    let expressions = vec![params];
    let mut form_repository = Box::new(CoreDataRepository::default());

    create_recursive_form_fields_by_form_id(
        username,
        processes,
        &expressions,
        &mut form_repository,
        connector
    ).await?;

    Ok(
        form_repository.molgenDbData
            .into_iter()
            .next()
            .and_then(|boxed_form| {
                // Attempt to downcast the Box<dyn IData> to Box<Form>
                boxed_form
                    .downcast::<Form>()
                    .ok()
                    .map(|boxed_form| *boxed_form)
            })
    )
}

async fn get_process_child_forms(
    username: &str,
    pivot_id: &str,
    form_value_id: &str,
    patient_id: &str,
    process_value_id: &str,
    processes: &[DbState<DBProcess>],
    include_inactives: bool,
    recursion_pattern: &str,
    connector: &dyn Client
) -> Result<Vec<Form>, WeldsError> {
    let child_form_value_expression = get_query_expression(
        QueryType::QueryChildFormValueResultData
    )?;

    let child_form_value_results = fetchDataAsync::<ChildFormValueResultData>(
        &child_form_value_expression,
        &[
            &pivot_id.to_string(),
            &patient_id.to_string(),
            &process_value_id.to_string(),
            &form_value_id.to_string(),
        ],
        connector
    ).await?;

    let form_id_expression = get_query_expression(QueryType::QueryFormIdByFormValueIdResultData)?;
    let mut forms = Vec::new();

    for child_form_value_result in child_form_value_results {
        let child_form_value_id = child_form_value_result.childFormValueId.clone();

        let child_form_id_results = fetchDataAsync::<FormIdResultData>(
            &form_id_expression,
            &[&child_form_value_id],
            connector
        ).await?;

        let Some(child_form_id_result) = child_form_id_results.first() else {
            continue;
        };

        let child_form_id = &child_form_id_result.formId;

        if child_form_id.is_empty() {
            continue;
        }

        let params = format!(
            "{};{};*;{}:{}:{}:{}:{}:{}",
            recursion_pattern,
            process_value_id,
            child_form_id,
            form_value_id,
            child_form_value_id,
            include_inactives,
            QueryType::QueryFormListByProcessIdResultData,
            QueryType::QueryFieldListResultData
        );

        if
            let Some(form) = build_recursive_child_form(
                username,
                processes,
                params,
                connector
            ).await?
        {
            forms.push(form);
        }
    }

    Ok(forms)
}

async fn get_template_child_forms(
    username: &str,
    pivot_id: &str,
    process_id: &str,
    processes: &[DbState<DBProcess>],
    include_inactives: bool,
    recursion_pattern: &str,
    connector: &dyn Client
) -> Result<Vec<Form>, WeldsError> {
    let expression = get_query_expression(QueryType::QueryFormIdByParentFieldIdResultData)?;

    let form_id_results = fetchDataAsync::<FormIdResultData>(
        &expression,
        &[&pivot_id.to_string()],
        connector
    ).await?;

    let mut forms = Vec::new();

    for form_id_result in form_id_results {
        let child_form_id = form_id_result.formId.clone();

        if child_form_id.is_empty() {
            continue;
        }

        let params = format!(
            "{};*;{};{}:::{}:{}:{}",
            recursion_pattern,
            process_id,
            child_form_id,
            include_inactives,
            QueryType::QueryFormListByProcessIdResultData,
            QueryType::QueryFieldListResultData
        );

        if
            let Some(form) = build_recursive_child_form(
                username,
                processes,
                params,
                connector
            ).await?
        {
            forms.push(form);
        }
    }

    Ok(forms)
}

pub(crate) async fn get_child_forms_recursively(
    username: &str,
    pivot_id: &str,
    form_value_id: Option<&String>,
    patient_id: Option<&String>,
    process_pivot_id: Option<&String>,
    processes: &[DbState<DBProcess>],
    include_inactives: bool,
    recursion_pattern: &str,
    connector: &dyn Client
) -> anyhow::Result<Option<Vec<Form>>, WeldsError> {
    let forms = match (patient_id, process_pivot_id, form_value_id) {
        (Some(patient_id), Some(process_value_id), Some(form_value_id)) => {
            get_process_child_forms(
                username,
                pivot_id,
                form_value_id,
                patient_id,
                process_value_id,
                processes,
                include_inactives,
                recursion_pattern,
                connector
            ).await?
        }
        (_, Some(process_id), _) => {
            get_template_child_forms(
                username,
                pivot_id,
                process_id,
                processes,
                include_inactives,
                recursion_pattern,
                connector
            ).await?
        }
        _ => {
            return Err(row_not_found());
        }
    };

    Ok((!forms.is_empty()).then_some(forms))
}
