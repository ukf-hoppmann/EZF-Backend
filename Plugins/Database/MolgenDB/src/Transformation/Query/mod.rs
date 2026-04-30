/// Retrieves the child forms associated with a given form value and process context.
///
/// This asynchronous function fetches child forms by performing the following steps:
/// 1. Executes a query to obtain child form value results based on the provided `formId`, `patientId`, `processValueId`, and `formValueId`.
/// 2. For each child form value result, retrieves the corresponding child form ID.
/// 3. Constructs query parameters and invokes a recursive function to build the form structure.
/// 4. Converts the resulting repository data into `Form` objects and collects them into a result vector.
///
/// # Arguments
/// * `username` - The username of the requesting user.
/// * `formId` - The ID of the parent form.
/// * `formValueId` - The value ID of the parent form.
/// * `patientId` - The ID of the patient associated with the forms.
/// * `processValueId` - The value ID of the process context.
/// * `processes` - A vector of process states relevant to the query.
/// * `includeInactives` - Whether to include inactive forms in the result.
/// * `connector` - The database client used for executing queries.
///
/// # Returns
/// Returns a `Result` containing an `Option<Vec<Form>>` with the found child forms, or a `WeldsError` on failure.
///
/// # Errors
/// Returns an error if any of the database queries or data conversions fail.
///
/// # Example
/// ```ignore
/// let child_forms = GetChildForms(
///     "user1",
///     &form_id,
///     &form_value_id,
///     &patient_id,
///     &process_value_id,
///     &processes,
///     false,
///     &connector,
/// ).await?;
/// ```
pub(crate) mod DBExport;
pub(crate) mod Entities;
pub(crate) mod FormFieldsByFormId;
pub(crate) mod FormListByProcessId;
pub(crate) mod Patientlist;
pub(crate) mod ProcessListByPatientId;
pub(crate) mod ProcessListTemplate;
pub(crate) mod RecursiveFormFieldsByFormId;
pub(crate) mod PatientRowCount;
pub(crate) mod UserGroups;
pub(crate) mod ViewProcessValuesByProcessId;
pub(crate) mod ViewProcessValuesByProcessIdRowCount;

use ::Entities::{
    Data::FormCore::Form,
    Interfaces::IDataRepository::IDataRepository,
    Repositories::CoreDataRepository::CoreDataRepository,
};
use welds::{ state::DbState, Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{ Scheme::{ ChildFormValueResultData, FormIdResultData }, process::DBProcess },
    Transformation::Query::RecursiveFormFieldsByFormId::CreateRecursiveFormFieldsByFormId,
};

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum CounterFunctions {
        GetViewProcessValuesByProcessIdRowCount = 0x1,
        GetPatientRowCount = 0x2,
    }
}

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriFilterTableKey {
        SORTCOLS = 0x1,
        FILTERCOLS = 0x2,
        STARTROW = 0x3,
        ENDROW = 0x4,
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

pub(crate) const STATIC_COLUMN_LABEL: &'static str = "STATIC";

pub(crate) fn parse_bool_flag(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case("true")
}

pub(crate) fn row_not_found() -> WeldsError {
    WeldsError::RowNowFound
}

pub(crate) fn HasErrors(parentForm: Option<&Form>, childs: &Vec<Form>, formValueId: &str) -> bool {
    let mut error = childs.is_empty();

    if let Some(parent) = parentForm {
        if parent.child_form_value_id.is_some() {
            error = error || formValueId.ne(parent.child_form_value_id.as_ref().unwrap());
        }

        error =
            error ||
            parent.parent_form_value_id
                .as_ref()
                .unwrap_or(&String::default())
                .eq(parent.child_form_value_id.as_ref().unwrap_or(&String::default()));
    }

    error =
        error ||
        childs
            .iter()
            .any(|c| {
                c.parent_form_value_id
                    .as_ref()
                    .unwrap_or(&String::default())
                    .eq(c.child_form_value_id.as_ref().unwrap_or(&String::default()))
            });

    error
}

pub(crate) async fn GetChildFormsRecursivly(
    username: &str,
    pivotId: &String, // if template it is the field id of the parent form, if process it is the form id of the parent form
    formValueId: Option<&String>,
    patientId: Option<&String>,
    processPivotId: Option<&String>, // if template it is the process id, if process it is the process value id
    processes: &[DbState<DBProcess>],
    includeInactives: bool,
    recursion_pattern: &str,
    connector: &dyn Client
) -> anyhow::Result<Option<Vec<Form>>, WeldsError> {
    let mut result = None;

    if patientId.is_some() && processPivotId.is_some() && formValueId.is_some() {
        let expression = GetQueryExpression(
            &QueryType::QueryChildFormValueResultData.to_string()
        ).unwrap();
        let formFormValueResults = fetchDataAsync::<ChildFormValueResultData>(
            &expression,
            &[pivotId, patientId.unwrap(), processPivotId.unwrap(), formValueId.unwrap()],
            connector
        ).await?;

        for formFormValueResult in formFormValueResults {
            let ref childFormValueId = formFormValueResult.childFormValueId;
            let expression = GetQueryExpression(
                &QueryType::QueryFormIdByFormValueIdResultData.to_string()
            ).unwrap();
            let childFormIdResults = fetchDataAsync::<FormIdResultData>(
                &expression,
                &[childFormValueId],
                connector
            ).await?;

            if !childFormIdResults.is_empty() {
                let childFormId = childFormIdResults.first().unwrap().formId.clone();

                let params = format!(
                    "{};{};*;{}:{}:{}:{}:{}:{}",
                    recursion_pattern,
                    processPivotId.unwrap(),
                    childFormId,
                    formValueId.unwrap(),
                    childFormValueId,
                    includeInactives,
                    QueryType::QueryFormListByProcessIdResultData.to_string(),
                    QueryType::QueryFieldListResultData.to_string()
                );

                let ref expressions = vec![params];

                let mut formRepository = Box::new(CoreDataRepository::default());
                CreateRecursiveFormFieldsByFormId(
                    username,
                    processes,
                    expressions,
                    &mut formRepository,
                    connector
                ).await?;

                let found_form = match formRepository.to_json(true) {
                    Ok(json) => {
                        let formsResult = serde_json::from_str::<Vec<Form>>(&json);
                        match formsResult {
                            Ok(forms) => Some(forms.first().unwrap().clone()),
                            Err(_) => None,
                        }
                    }
                    Err(_) => None,
                };
                if let Some(form) = found_form {
                    result.get_or_insert_with(Vec::default).push(form);
                }
            }
        }
    } else {
        // is template if patient id, process value id or form value id is not provided, we assume that the caller wants to get all child forms for a given form id (pivotId)
        let expression = GetQueryExpression(
            &QueryType::QueryFormIdByParentFieldIdResultData.to_string()
        ).unwrap();
        let formIdResults = fetchDataAsync::<FormIdResultData>(
            &expression,
            &[pivotId],
            connector
        ).await?;

        for formIdResult in formIdResults {
            let ref childFormId = formIdResult.formId;

            if !childFormId.is_empty() {
                let params = format!(
                    "{};*;{};{}:::{}:{}:{}",
                    recursion_pattern,
                    processPivotId.as_ref().unwrap(), // is the process id for template
                    childFormId,
                    includeInactives,
                    QueryType::QueryFormListByProcessIdResultData.to_string(),
                    QueryType::QueryFieldListResultData.to_string()
                );

                let ref expressions = vec![params];

                let mut formRepository = Box::new(CoreDataRepository::default());
                CreateRecursiveFormFieldsByFormId(
                    username,
                    processes,
                    expressions,
                    &mut formRepository,
                    connector
                ).await?;

                let found_form = match formRepository.to_json(true) {
                    Ok(json) => {
                        let formsResult = serde_json::from_str::<Vec<Form>>(&json);
                        match formsResult {
                            Ok(forms) => Some(forms.first().unwrap().clone()),
                            Err(_) => None,
                        }
                    }
                    Err(_) => None,
                };
                if let Some(form) = found_form {
                    result.get_or_insert_with(Vec::default).push(form);
                }
            }
        }
    }

    Ok(result)
}
