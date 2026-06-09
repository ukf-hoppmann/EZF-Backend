/// Exports datasets for patients accessible by the given user, writing each dataset as a JSON file.
///
/// This function performs the following steps:
/// 1. Parses the export file path from the provided `expressions`.
/// 2. Fetches the user by `username` and retrieves their user ID.
/// 3. Determines the user group IDs for the user.
/// 4. Reads all patients created by users in the determined user groups.
/// 5. Reads all processes from the database.
/// 6. For each patient:
///     - Builds a `Dataset` struct with patient and creator information.
///     - Fetches all process values associated with the patient.
///     - For each process value:
///         - Builds a `Process` struct and attaches it to the dataset.
///         - Fetches all forms associated with the process.
///         - For each form:
///             - Maps the form data and attaches it to the process.
///         - Writes the dataset as a pretty-printed JSON file to the specified path.
/// 7. Updates the `repository` with the total number of exported datasets.
/// 8. Returns the total count of exported datasets.
///
/// # Arguments
/// * `username` - The name of the user performing the export.
/// * `expressions` - A slice of strings containing export parameters (including the file path).
/// * `repository` - A mutable reference to a `ResultDataRepository` for storing the result.
/// * `transaction` - The database transaction context.
///
/// # Returns
/// Returns the total number of exported datasets as a `Result<u64, WeldsError>`.
///
/// # Errors
/// Returns an error if any database operation fails, if parameters are invalid, or if required data is missing.
///
/// # Example
/// ```ignore
/// let count = dataset_export("user1", &["export:/tmp"], &mut repo, &transaction).await?;
/// println!("Exported {} datasets", count);
/// ```
use crate::DataAccess::PatientReader::PatientReader::read_patient_table;
use crate::DataAccess::ProcessReader::ProcessReader::read_process_table;
use crate::DataAccess::SqlAssets::get_query_expression;
use crate::Filtering::CachedFilterManager::CREATED_BY_COLUMN;
use crate::InternalData::Scheme::FormValueIdResultData;
use crate::InternalData::patient::DBPatient;
use crate::InternalData::process::DBProcess;
use crate::Transformation::Query::FormFieldsByFormId::create_form_fields_by_form_id;
use crate::Transformation::Query::get_initial_created_timestamp;
use crate::Transformation::Write::DBImport::Creator;
use crate::{
    InternalData::{
        users::DBUser,
        Scheme::{ FormListByProcessIdResultData, ProcessValueIdByPatientIdResultData },
    },
    Transformation::Query::{ UserGroups::CreateUserGroupIds },
};
use Common::Helper::Functions::create_recursive_pattern;
use Entities::Data::FieldCore::Field;
use serde::{ Deserialize, Serialize };
use serde_json::Value;
use uuid::Uuid;
use welds::state::DbState;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{ FormCore::Form, Result::ResultData },
    Interfaces::IDataRepository::IDataRepository,
    Repositories::{
        CoreDataRepository::CoreDataRepository,
        ResultDataRepository::ResultDataRepository,
    },
};
use Infrastructure::Datasource::{ QueryType, RECURSIVE_VALUE, STEP_NEXT_RECURSIVE_VALUE };

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dataset {
    pub id: String,
    #[serde(rename = "first_name")]
    pub first_name: String,
    #[serde(rename = "last_name")]
    pub last_name: String,
    #[serde(rename = "primary_hospital_id")]
    pub primary_hospital_id: String,
    pub sex: String,
    #[serde(rename = "date_of_birth")]
    pub date_of_birth: String,
    #[serde(rename = "createdBy")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub createdBy: Option<Creator>,
    #[serde(rename = "process")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process: Option<Process>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Process {
    #[serde(rename = "process_id")]
    pub process_id: Option<String>,
    #[serde(rename = "process_name")]
    pub process_name: String,
    #[serde(rename = "process_value_id")]
    pub process_value_id: String,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "created_at")]
    pub initial_created_at: Value,
    #[serde(rename = "forms")]
    pub forms: Vec<FormData>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FormData {
    #[serde(rename = "form_id")]
    pub form_id: Option<String>,
    #[serde(rename = "form_name")]
    pub form_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "form_label")]
    pub form_label: Option<String>,
    #[serde(rename = "parent_form_value_id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_form_value_id: Option<String>,
    #[serde(rename = "form_value_id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child_form_value_id: Option<String>,
    #[serde(rename = "form_position")]
    pub form_position: i32,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "created_at")]
    pub initial_created_at: Value,
    #[serde(rename = "form_fields")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form_fields: Option<Vec<FormField>>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FormField {
    #[serde(rename = "field_id")]
    pub field_id: Option<String>,
    #[serde(rename = "field_name")]
    pub field_name: String,
    #[serde(rename = "field_label")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_label: Option<String>,
    #[serde(rename = "field_type")]
    pub field_type: String,
    #[serde(rename = "field_value")]
    pub field_value: Value,
    #[serde(rename = "field_order")]
    pub field_order: i32,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "field_option_values")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_option_values: Option<Vec<String>>,
    #[serde(rename = "enum_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_options: Option<Vec<EnumOption>>,
    #[serde(rename = "field_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_options: Option<Vec<FieldOption>>,
    #[serde(rename = "child_forms")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child_forms: Option<Vec<FormData>>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnumOption {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub option: String,
    pub position: i32,
    pub active: Option<bool>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
struct OptionValues {
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<Vec<String>>,
    #[serde(rename = "inactive")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<Vec<String>>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FieldOption {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub option: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<OptionValues>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
}

async fn fetch_process_values(
    patient_id: &str,
    transaction: &dyn Client
) -> Result<Vec<DbState<ProcessValueIdByPatientIdResultData>>, WeldsError> {
    let query = get_query_expression(QueryType::QueryProcessValueIdByPatientIdResultData)?;

    fetchDataAsync::<ProcessValueIdByPatientIdResultData>(
        &query,
        &[&patient_id.to_string()],
        transaction
    ).await
}

async fn fetch_forms(
    process_id: &str,
    transaction: &dyn Client
) -> Result<Vec<DbState<FormListByProcessIdResultData>>, WeldsError> {
    let query = get_query_expression(QueryType::QueryFormListByProcessIdResultData)?;

    fetchDataAsync::<FormListByProcessIdResultData>(
        &query,
        &[&false, &process_id.to_string()],
        transaction
    ).await
}

async fn map_form(
    username: &str,
    recursion_pattern: &str,
    pv: &ProcessValueIdByPatientIdResultData,
    form_result: &FormListByProcessIdResultData,
    processes: &Vec<DbState<DBProcess>>,
    transaction: &dyn Client
) -> Result<Option<FormData>, WeldsError> {
    let params = format!(
        "{};{};*;{}:{}:{}:{}",
        recursion_pattern,
        pv.id,
        form_result.form_id,
        false,
        QueryType::QueryFormListByProcessIdResultData,
        QueryType::QueryFieldListResultData
    );

    let expressions = vec![params];
    let mut repo = Box::new(CoreDataRepository::default());

    let export = true;
    create_form_fields_by_form_id(
        export,
        username,
        processes,
        &expressions,
        &mut repo,
        transaction
    ).await?;

    let json = repo.to_json(true).ok();
    let forms: Vec<Form> = json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    let mut form = forms.into_iter().find(|f| f.form_id.as_ref() == Some(&form_result.form_id));

    let form_value_expression = get_query_expression(QueryType::QueryFormValueIdResultData)?;

    let form_value_results = fetchDataAsync::<FormValueIdResultData>(
        &form_value_expression,
        &[&pv.patientId, &pv.id, form.as_ref().unwrap().form_id.as_ref().unwrap()],
        transaction
    ).await?;

    if !form_value_results.is_empty() {
        let form_value_result = form_value_results.first().unwrap();
        if let Some(f) = form.as_mut() {
            f.initial_created_at = if !form_value_result.id.is_empty() {
                let ref value_id = form_value_result.id;
                match
                    get_initial_created_timestamp(
                        &get_query_expression(
                            QueryType::QueryInitialCreatedAtByFormValueIdResultData
                        )?,
                        value_id,
                        transaction
                    ).await
                {
                    Ok(ts) => ts,
                    Err(_) => None,
                }
            } else {
                None
            };
        }
    }

    Ok(form.map(|f| map_form_data(&f)))
}

async fn fetch_creator(
    creator_id: &str,
    transaction: &dyn Client
) -> Result<Vec<DbState<DBUser>>, WeldsError> {
    let query = get_query_expression(QueryType::QueryUserById)?;

    let result = fetchDataAsync::<DBUser>(&query, &[&creator_id.to_string()], transaction).await?;
    Ok(result)
}

async fn fetch_user_by_name(
    username: &str,
    transaction: &dyn Client
) -> Result<Vec<DbState<DBUser>>, WeldsError> {
    let query = get_query_expression(QueryType::QueryUserByName)?;

    let result = fetchDataAsync::<DBUser>(&query, &[&username.to_string()], transaction).await?;
    Ok(result)
}

async fn build_dataset(
    patient: &DbState<DBPatient>,
    user_id: &str,
    transaction: &dyn Client
) -> Result<Dataset, WeldsError> {
    let creator = fetch_creator(&patient.created_by, transaction).await?;

    let assigned_creator = if patient.created_by == *user_id {
        None
    } else {
        Some(map_creator(creator.first().unwrap(), user_id))
    };

    Ok(Dataset {
        id: patient.id.to_string(),
        first_name: patient.first_name.clone().unwrap(),
        last_name: patient.last_name.clone().unwrap(),
        primary_hospital_id: patient.primary_hospital_id.clone().unwrap(),
        sex: patient.sex.clone().unwrap(),
        date_of_birth: patient.date_of_birth.clone().unwrap().to_string(),
        createdBy: assigned_creator,
        process: None,
    })
}

fn CreateMappedChildFieldData(
    isTemplate: bool,
    exportStarted: bool,
    form_fields: &Option<Vec<Field>>
) -> Vec<FormField> {
    let result = form_fields.as_ref().map(|fields| {
        fields
            .iter()
            .map(|field| {
                let newFieldValue = field.field_value.clone();
                let assignedFieldId = match isTemplate {
                    true => None,
                    false => field.field_id.clone(),
                };
                let formField = FormField {
                    field_id: assignedFieldId,
                    field_name: field.field_name.clone(),
                    field_label: field.field_label.clone(),
                    field_type: field.field_type.clone(),
                    field_value: newFieldValue.clone(),
                    field_order: field.field_order.unwrap(),
                    active: field.active,
                    child_forms: CreateRecursiveMappedChildFormData(
                        isTemplate,
                        exportStarted,
                        &field.field_child_forms
                    ),
                    // TODO GKO: We need to decide how to handle the IDs for enum options and field options when creating templates. For now, we will set the IDs to None for templates and retain them for non-template exports. This way, we can ensure that the exported data is consistent with the original data structure while also allowing for flexibility in how templates are created and used.
                    // field_option_values: field.field_option_values.clone(),
                    enum_options: field.enum_options.as_ref().map(|options| {
                        options
                            .iter()
                            .map(|opt| {
                                let assignedOptionId = match isTemplate {
                                    true => None,
                                    false => opt.id.clone(),
                                };
                                EnumOption {
                                    id: assignedOptionId,
                                    option: opt.option.clone(),
                                    position: opt.position.unwrap(),
                                    active: opt.active,
                                }
                            })
                            .collect()
                    }),
                    field_options: field.field_options.as_ref().map(|options| {
                        options
                            .iter()
                            .map(|opt| {
                                let assignedOptionId = match isTemplate {
                                    true => None,
                                    false => opt.id.clone(),
                                };
                                FieldOption {
                                    id: assignedOptionId,
                                    option: opt.option.clone(),
                                    value: match opt.value.as_ref() {
                                        Some(v) => {
                                            Some(OptionValues {
                                                on: v.on.clone(),
                                                off: v.off.clone(),
                                            })
                                        }
                                        None => None,
                                    },
                                    active: opt.active,
                                }
                            })
                            .collect()
                    }),
                    ..Default::default()
                };
                formField
            })
            .collect()
    });

    result.unwrap_or_default()
}

fn CreateRecursiveMappedChildFormData(
    isTemplate: bool,
    exportStarted: bool,
    child_forms: &Option<Vec<Form>>
) -> Option<Vec<FormData>> {
    if child_forms.is_none() {
        return None;
    }

    let result = child_forms.as_ref().map(|form| {
        form.iter()
            .map(|f| {
                let assignedFormId = match isTemplate {
                    true => None,
                    false => f.form_id.clone(),
                };

                let childFormValueId = f.child_form_value_id.clone();
                let exportStarted = match exportStarted {
                    true => (false, None),
                    false => (exportStarted, f.parent_form_value_id.clone()),
                    // We only want to set the exportStarted flag for the first level of child forms, which is determined by the parent form's exportStarted value. Once we have processed the first level of child forms, we set exportStarted to false for any further nested child forms. This way, we can ensure that the exportStarted flag is only true for the first level of child forms and not for any deeper nested forms.
                };

                FormData {
                    form_id: assignedFormId,
                    form_name: f.form_name.clone(),
                    form_label: f.form_label.clone(),
                    form_position: f.form_position,
                    active: f.active,
                    parent_form_value_id: exportStarted.1,
                    child_form_value_id: childFormValueId,
                    initial_created_at: f.initial_created_at
                        .as_ref()
                        .cloned()
                        .unwrap_or(Value::Null),
                    form_fields: Some(
                        CreateMappedChildFieldData(isTemplate, exportStarted.0, &f.form_fields)
                    ),
                }
                // We create a new FormData instance for each child form, mapping the properties from the original Form. The form_id is set to None if we are creating a template, otherwise it retains the original form_id. The parent_form_value_id is set based on the exportStarted flag, ensuring that only the first level of child forms has this value set, while deeper nested forms will have it set to None. The child_form_value_id is retained from the original form. The form_fields are created by calling CreateMappedChildFieldData, which handles the mapping of fields and their nested child forms recursively.
            })
            .collect()
    });
    result
}

fn map_form_data(form: &Form) -> FormData {
    FormData {
        form_id: form.form_id.clone(),
        form_name: form.form_name.clone(),
        form_label: form.form_label.clone(),
        form_position: form.form_position,
        active: form.active,
        parent_form_value_id: form.parent_form_value_id.clone(),
        child_form_value_id: form.child_form_value_id.clone(),
        initial_created_at: form.initial_created_at.as_ref().cloned().unwrap_or(Value::Null),
        form_fields: Some(form.form_fields.as_ref().unwrap().iter().map(map_field).collect()),
    }
}

fn map_field(field: &Field) -> FormField {
    FormField {
        field_id: field.field_id.clone(),
        field_name: field.field_name.clone(),
        field_label: field.field_label.clone(),
        field_type: field.field_type.clone(),
        field_value: field.field_value.clone(),
        field_order: field.field_order.unwrap(),
        active: field.active,
        // TODO GKO: We need to decide how to handle the IDs for enum options and field options when creating templates. For now, we will set the IDs to None for templates and retain them for non-template exports. This way, we can ensure that the exported data is consistent with the original data structure while also allowing for flexibility in how templates are created and used.
        // field_option_values: field.field_option_values.clone(),
        child_forms: CreateRecursiveMappedChildFormData(false, true, &field.field_child_forms),
        enum_options: field.enum_options.as_ref().map(|opts| {
            opts.iter()
                .map(|o| EnumOption {
                    id: o.id.clone(),
                    option: o.option.clone(),
                    position: o.position.unwrap(),
                    active: o.active,
                })
                .collect()
        }),
        field_options: field.field_options.as_ref().map(|opts| {
            opts.iter()
                .map(|o| FieldOption {
                    id: o.id.clone(),
                    option: o.option.clone(),
                    value: match o.value.as_ref() {
                        Some(v) => {
                            Some(OptionValues {
                                on: v.on.clone(),
                                off: v.off.clone(),
                            })
                        }
                        None => None,
                    },
                    active: o.active,
                })
                .collect()
        }),
        ..Default::default()
    }
}

fn map_creator(creator: &DbState<DBUser>, user_id: &str) -> Creator {
    Creator {
        id: creator.id.to_string(),
        username: creator.username.clone().unwrap(),
        first_name: creator.first_name.clone().unwrap(),
        last_name: creator.last_name.clone().unwrap(),
        api_key: creator.api_key.clone(),
        created_by: user_id.to_string(),
        created_at: creator.created_at,
        changed_at: creator.changed_at,
    }
}

async fn build_process(
    pv: &ProcessValueIdByPatientIdResultData,
    processes: &Vec<DbState<DBProcess>>,
    transaction: &dyn Client
) -> anyhow::Result<Process, WeldsError> {
    let db_process = processes
        .iter()
        .find(|p| p.id == pv.processId)
        .unwrap();

    let process = Process {
        process_id: Some(db_process.id.to_string()),
        process_name: db_process.process_name.clone(),
        active: Some(db_process.active),
        process_value_id: pv.id.clone(),
        initial_created_at: if !pv.id.is_empty() {
            let ref value_id = pv.id;
            get_initial_created_timestamp(
                &get_query_expression(QueryType::QueryInitialCreatedAtByProcessValueIdResultData)?,
                value_id,
                transaction
            ).await?.unwrap_or(Value::Null)
        } else {
            Value::Null
        },
        ..Default::default()
    };

    Ok(process)
}

fn write_dataset_file(filename: &str, dataset: &Dataset, count: u64) {
    let json = serde_json::to_string_pretty(dataset).unwrap();

    match std::fs::write(filename, json) {
        Ok(_) => log::info!("{:>6}. Exported '{}'", count, filename),
        Err(e) => log::error!("{:>6}. Failed '{}': {}", count, filename, e),
    }
}

pub(crate) async fn dataset_export(
    username: &str,
    expressions: &[String],
    repository: &mut Box<ResultDataRepository>,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let (_, file_path) = expressions
        .get(0)
        .and_then(|e| e.split_once(":"))
        .ok_or_else(|| WeldsError::InsertFailed("Invalid parameters".into()))?;

    let user = fetch_user_by_name(username, transaction).await?;
    let user_id = &user.first().ok_or_else(|| WeldsError::RowNowFound)?.id;

    let elements = CreateUserGroupIds(false, username, transaction).await?;
    let patients = read_patient_table(CREATED_BY_COLUMN, &elements, transaction).await?;
    let processes = read_process_table(transaction).await?;

    let mut dataset_count = 0;
    let recursion_pattern = create_recursive_pattern((RECURSIVE_VALUE, STEP_NEXT_RECURSIVE_VALUE));

    for patient in patients {
        let mut dataset = build_dataset(&patient, user_id, transaction).await?;

        let process_values = fetch_process_values(&patient.id, transaction).await?;

        for pv in process_values {
            let process_data = build_process(&pv, &processes, transaction).await?;
            dataset.process = Some(process_data);

            let forms = fetch_forms(&pv.processId, transaction).await?;

            for form_result in forms {
                if
                    let Some(form) = map_form(
                        username,
                        &recursion_pattern,
                        &pv,
                        &form_result,
                        &processes,
                        transaction
                    ).await?
                {
                    dataset.process.as_mut().unwrap().forms.push(form);
                }
            }

            let filename = format!(
                "{}/PATIENT<{}>_{}.json",
                file_path,
                patient.primary_hospital_id.as_ref().unwrap(),
                pv.id
            );

            dataset_count += 1;
            write_dataset_file(&filename, &dataset, dataset_count);
        }
    }

    repository.result = Some(
        Box::new(ResultData {
            id: Uuid::default(),
            result: dataset_count.to_string(),
        })
    );

    Ok(dataset_count)
}
