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
use crate::Transformation::Query::DBExport::{
    CreateRecursiveMappedChildFormData, Dataset, EnumOption, FieldOption, FormData, FormField,
    Process,
};
use crate::Transformation::Write::DBImport::DatasetImporter::Creator;
use crate::{
    DataAccess::{
        PatientReader::PatientReader::readPatientTable,
        ProcessReader::ProcessReader::readProcessTable, SqlScripts::GetQueryExpression,
    },
    Filtering::CachedFilterManager::CREATEDBY_COLUMN,
    InternalData::{
        users::DBUser,
        Scheme::{FormListByProcessIdResultData, ProcessValueIdByPatientIdResultData},
    },
    Transformation::Query::{
        FormFieldsByFormId::CreateFormFieldsByFormId, UserGroups::CreateUserGroupIds,
    },
};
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
                GetQueryExpression(&QueryType::QueryFormListByProcessIdResultData.to_string())
                    .unwrap();
            let formListResult = fetchDataAsync::<FormListByProcessIdResultData>(
                &formlistExpression,
                &[&false, processId],
                transaction,
            )
            .await?;

            let exportStarted = true;
            for formResult in formListResult.iter() {
                let formId = formResult.form_id.clone();

                let params = format!(
                    "{};*;{}:{}:{}:{}",
                    processValueId,
                    formId,
                    false.to_string(),
                    QueryType::QueryFormListByProcessIdResultData.to_string(),
                    QueryType::QueryFieldListResultData.to_string(),
                );

                let ref expressions = vec![params];

                let mut formRepository = Box::new(CoreDataRepository::default());
                CreateFormFieldsByFormId(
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
                                            child_forms: CreateRecursiveMappedChildFormData(
                                                isTemplate,
                                                exportStarted,
                                                &field.child_forms,
                                            ),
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
