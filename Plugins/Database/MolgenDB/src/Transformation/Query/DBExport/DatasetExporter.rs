/// Exports patient datasets to JSON files based on the provided expressions and user context.
///
/// This asynchronous function retrieves patient data, their associated processes, and forms,
/// then serializes each patient's dataset into a JSON file. The export is performed for each
/// patient found by the given user and expressions. The function also logs the result of each
/// file export operation and updates the provided `ResultDataRepository` with the export result.
///
/// # Arguments
///
/// * `username` - The username of the user requesting the export.
/// * `expressions` - A vector of string expressions used to parameterize the export (e.g., file path).
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` for storing the export result.
/// * `transaction` - A reference to a database transaction client.
///
/// # Returns
///
/// Returns a `Result` containing the number of exported datasets (`u64`) on success,
/// or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns an error if:
/// - The user is not found.
/// - The expressions are invalid.
/// - Any database or file operation fails.
///
/// # Side Effects
///
/// - Writes JSON files to the specified file path for each exported patient dataset.
/// - Logs success or failure for each export operation.
/// - Updates the provided repository with the export result.
///
/// # Example
///
/// ```ignore
/// let count = DatasetExport("user1", &vec!["false:/tmp/export".to_string()], &mut repository, &transaction).await?;
/// println!("Exported {} datasets", count);
/// ```
use crate::Transformation::Write::DBImport::DatasetImporter::Creator;
use crate::{
    DataAccess::{
        PatientReader::PatientReader::readPatientTable,
        ProcessReader::ProcessReader::readProcessTable, SqlScripts::GetQueryExpression,
    },
    Filtering::CachedFilterManager::CREATEDBY_COLUMN,
    InternalData::{
        users::DBUser,
        Scheme::{FormListResultData, ProcessValueIdByPatientIdResultData},
    },
    Transformation::Query::{
        FormFieldsByFormId::CreateFormFieldsByFormId, UserGroups::CreateUserGroupIds,
    },
};
use chrono::NaiveDateTime;
use serde_derive::Deserialize;
use serde_derive::Serialize;
use serde_json::Value;
use uuid::Uuid;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{FormCore::Form, Result::ResultData},
    Interfaces::IDataRepository::IDataRepository,
    Repositories::{
        CoreDataRepository::CoreDataRepository, ResultDataRepository::ResultDataRepository,
    },
};
use Infrastructure::Datasource::QueryType;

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
    #[serde(rename = "process_active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_active: Option<bool>,
    #[serde(rename = "created_at")]
    pub created_at: NaiveDateTime,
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
    #[serde(rename = "child_form_value_id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child_form_value_id: Option<String>,
    #[serde(rename = "form_position")]
    pub form_position: i32,
    #[serde(rename = "form_active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form_active: Option<bool>,
    #[serde(rename = "form_fields")]
    pub form_fields: Vec<FormField>,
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
    #[serde(rename = "field_mandatory")]
    pub field_mandatory: bool,
    #[serde(rename = "field_order")]
    pub field_order: i32,
    #[serde(rename = "field_active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_active: Option<bool>,
    #[serde(rename = "enum_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_options: Option<Vec<EnumOption>>,
    #[serde(rename = "field_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_options: Option<Vec<FieldOption>>,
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
#[serde(rename_all = "camelCase")]
struct FieldOption {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub option: String,
    pub active: Option<bool>,
}

pub(crate) async fn DatasetExport(
    username: &str,
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userByNameExpression = GetQueryExpression(&QueryType::QueryUserByName.to_string()).unwrap();
    let user =
        fetchDataAsync::<DBUser>(&userByNameExpression, &[&username.to_string()], transaction)
            .await?;

    if user.is_empty() {
        return Err(WeldsError::InsertFailed(format!(
            "- '{}' not found",
            username
        )));
    }

    let ref userId = user.first().unwrap().id;
    let parameters = expressions[0].split_once(":");
    if parameters.is_none() {
        return Err(WeldsError::InsertFailed(
            "- Invalid parameters for Dataset Exporter".to_string(),
        ));
    }

    let ref mut datasetResult = 0;
    let ref filePath = parameters.as_ref().unwrap().1.to_string();
    let isTemplate = false; //parameters.as_ref().unwrap().0.parse::<bool>().unwrap();

    let ref elements = CreateUserGroupIds(false, username, transaction).await?;
    let result = readPatientTable(CREATEDBY_COLUMN, elements, transaction).await?;
    let ref processes = readProcessTable(transaction).await?;

    for patient in result.iter() {
        let ref patientId = patient.id.clone();
        let piz = patient.primary_hospital_id.as_ref().unwrap();
        let ref mut processId = "<NOT_ASSIGNED>".to_string();
        let ref mut processValueId = "<NOT_ASSIGNED>".to_string();
        let ref mut filename = format!("{}/PATIENT<{}>_{}.json", filePath, piz, processValueId);

        let userByIdExpression = GetQueryExpression(&QueryType::QueryUserById.to_string()).unwrap();
        let userResult =
            fetchDataAsync::<DBUser>(&userByIdExpression, &[&patient.created_by], transaction)
                .await?;

        let haveSystemUser = patient.created_by.eq(userId);

        let creator = userResult.first().unwrap();
        let assignedCreator = match haveSystemUser {
            true => None,
            false => Some(Creator {
                id: creator.id.to_string(),
                username: creator.username.clone().unwrap(),
                first_name: creator.first_name.clone().unwrap(),
                last_name: creator.last_name.clone().unwrap(),
                api_key: creator.api_key.clone(),
                created_by: userId.clone(),
                created_at: creator.created_at,
                changed_at: creator.changed_at,
            }),
        };

        let mut dataset = Dataset {
            id: patient.id.to_string(),
            first_name: patient.first_name.as_ref().unwrap().clone(),
            last_name: patient.last_name.as_ref().unwrap().clone(),
            primary_hospital_id: piz.clone(),
            sex: patient.sex.as_ref().unwrap().clone(),
            date_of_birth: patient.date_of_birth.as_ref().unwrap().to_string(),
            createdBy: assignedCreator.clone(),
            process: None,
        };

        let expression =
            GetQueryExpression(&QueryType::QueryProcessValueIdByPatientIdResultData.to_string())
                .unwrap();
        let processValues = fetchDataAsync::<ProcessValueIdByPatientIdResultData>(
            &expression,
            &[patientId],
            transaction,
        )
        .await?;

        for processValue in processValues.iter() {
            *processId = processValue.processId.clone();
            *processValueId = processValue.id.clone();
            *filename = format!("{}/PATIENT<{}>_{}.json", filePath, piz, processValueId);

            let dbProcessData = processes.iter().find(|p| p.id.eq(processId)).unwrap();

            let assignedProcessId = match isTemplate {
                true => None,
                false => Some(dbProcessData.id.to_string()),
            };

            let processData = Process {
                process_id: assignedProcessId,
                process_name: dbProcessData.process_name.clone(),
                process_active: Some(dbProcessData.active),
                process_value_id: processValueId.to_string(),
                created_at: dbProcessData.created_at,
                forms: Vec::new(),
            };

            dataset.process = Some(processData);

            let formlistExpression =
                GetQueryExpression(&QueryType::QueryFormListResultData.to_string()).unwrap();
            let formListResult = fetchDataAsync::<FormListResultData>(
                &formlistExpression,
                &[&false, processId],
                transaction,
            )
            .await?;

            for formResult in formListResult.iter() {
                let formId = formResult.form_id.clone();

                let params = format!(
                    "{};*;{}:{}:{}:{}",
                    processValueId,
                    formId,
                    false.to_string(),
                    QueryType::QueryFormListResultData.to_string(),
                    QueryType::QueryFieldListResultData.to_string(),
                );

                let ref expressions = vec![params];

                let exportData = true;
                let mut formRepository = Box::new(CoreDataRepository::default());
                CreateFormFieldsByFormId(
                    exportData,
                    username,
                    processes,
                    expressions,
                    &mut formRepository,
                    transaction,
                )
                .await?;

                if let Ok(json) = formRepository.to_json(true) {
                    let formsResult = serde_json::from_str::<Vec<Form>>(&json);
                    if let Ok(forms) = formsResult.as_ref() {
                        let foundFormOption = forms
                            .iter()
                            .find(|f| f.form_id.as_ref().unwrap().eq(&formId));

                        if let Some(foundForm) = foundFormOption {
                            let assignedFormId = match isTemplate {
                                true => None,
                                false => foundForm.form_id.clone(),
                            };
                            let formData = FormData {
                                form_id: assignedFormId,
                                form_name: foundForm.form_name.clone(),
                                form_label: foundForm.form_label.clone(),
                                form_position: foundForm.form_position,
                                form_active: foundForm.active,
                                parent_form_value_id: foundForm.parent_form_value_id.clone(),
                                child_form_value_id: foundForm.child_form_value_id.clone(),
                                form_fields: foundForm
                                    .form_fields
                                    .as_ref()
                                    .unwrap()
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
                                            field_mandatory: field.field_mandatory.unwrap(),
                                            field_order: field.field_order.unwrap(),
                                            field_active: field.active,
                                            enum_options: field.enum_options.as_ref().map(
                                                |options| {
                                                    options
                                                        .iter()
                                                        .map(|opt| {
                                                            let assignedOptionId = match isTemplate
                                                            {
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
                                                },
                                            ),
                                            field_options: field.field_options.as_ref().map(
                                                |options| {
                                                    options
                                                        .iter()
                                                        .map(|opt| {
                                                            let assignedOptionId = match isTemplate
                                                            {
                                                                true => None,
                                                                false => opt.id.clone(),
                                                            };
                                                            FieldOption {
                                                                id: assignedOptionId,
                                                                option: opt.option.clone(),
                                                                active: opt.active,
                                                            }
                                                        })
                                                        .collect()
                                                },
                                            ),
                                        };
                                        formField
                                    })
                                    .collect(),
                            };

                            dataset.process.as_mut().unwrap().forms.push(formData);
                        }
                    }
                }
            }
        }

        *datasetResult += 1;
        let serializedDataset = serde_json::to_string_pretty(&dataset).unwrap();
        match std::fs::write(&filename, serializedDataset) {
            Err(e) => {
                let fmt = format!(
                    "{:>6}. Export to file '{}' has failed - error: {}.",
                    *datasetResult,
                    &filename,
                    &e.raw_os_error().unwrap().to_string()
                );
                Common::Logging::Logger::Log::Dump(
                    "{}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&fmt],
                );
            }
            Ok(_) => {
                let fmt = format!(
                    "{:>6}. Exported file '{}' successfully.",
                    *datasetResult, &filename
                );
                Common::Logging::Logger::Log::Dump(
                    "{}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Info,
                    &[&fmt],
                );
            }
        }
    }

    let resultData = Box::new(ResultData {
        id: Uuid::default(),
        result: datasetResult.to_string(),
    });

    repository.result = Some(resultData);

    Ok(*datasetResult)
}
