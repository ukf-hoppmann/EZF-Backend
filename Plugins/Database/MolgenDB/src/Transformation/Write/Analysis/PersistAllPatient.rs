/// Persists all patient data for database analysis and generates debug output.
///
/// This function is only available when the `analyse_db` feature is enabled. It performs the following steps:
/// - Fetches the user by the provided username.
/// - Parses the provided SQL expressions to determine which write operations to perform.
/// - Iterates over all patients created by the user, and for each patient:
///     - Retrieves associated process values.
///     - For each process value, retrieves related forms and their fields.
///     - For each form and field, reads and writes form values, collecting both read and write results.
///     - Appends detailed debug information for each operation to both a formatted text output and a CSV output.
/// - Writes the collected debug information to files in the user's home directory (`allpatientsdebug.dat` and `allpatientsdebug.csv`).
///
/// # Arguments
/// * `username` - The name of the user whose patients should be persisted.
/// * `expressions` - A vector of strings containing SQL expression identifiers, separated by colons.
/// * `_repository` - A mutable reference to a `PersistDataRepository` (not used directly in this function).
/// * `transaction` - A reference to a database transaction client.
///
/// # Returns
/// Returns the number of affected rows as a `Result<u64, WeldsError>`.
///
/// # Errors
/// Returns an error if the user is not found, if any database operation fails, or if required expressions are missing.
///
/// # Side Effects
/// Writes debug output files to the user's home directory under the `log` subdirectory.
///
/// # Feature
/// This function is only compiled when the `analyse_db` feature is enabled.
use crate::{
    DataAccess::{
        PatientReader::PatientReader::readPatientTable,
        ProcessReader::ProcessReader::readProcessTable,
        SqlScripts::{GetQueryExpression, GetWriteExpression},
    },
    Filtering::CachedFilterManager::CREATEDBY_COLUMN,
    InternalData::{
        users::DBUser,
        Scheme::{FormListResultData, ProcessValueIdByPatientIdResultData},
    },
    Transformation::{
        Query::{FormFieldsByFormId::CreateFormFieldsByFormId, UserGroups::CreateUserGroupIds},
        Write::DBImport::ProcessDataset::{
            FetchFormValueChangedAt, FetchFormValueCreatedAt, FetchFormValueCreatedBy,
            FetchFormValueData, FetchFormValueId, InsertValues,
        },
    },
};
use welds::{Client, WeldsError};
use Common::{
    Database::MsSqlWorker::fetchDataAsync,
    Helper::Functions::{getHomeDir, writefilefromstring},
};
use Entities::{
    Data::FormCore::Form,
    Interfaces::IDataRepository::IDataRepository,
    Repositories::{
        CoreDataRepository::CoreDataRepository, PersistDataRepository::PersistDataRepository,
    },
};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) async fn PersistAllPatientsForDatabaseAnalysis(
    username: &str,
    expressions: &Vec<String>,
    _repository: &mut Box<PersistDataRepository>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUserByName.to_string()).unwrap();
    let user =
        fetchDataAsync::<DBUser>(&userExpression, &[&username.to_string()], transaction).await?;

    if user.is_empty() {
        return Err(WeldsError::InsertFailed(format!(
            "- '{}' not found",
            username
        )));
    }

    let ref userId = user.first().unwrap().id;

    let ref mut affectedRows = 0;
    let ref mut insertProcessValuesExpression = String::default();
    let ref mut updateProcessValuesExpression = String::default();
    let ref mut insertFormValuesExpression = String::default();
    let ref mut updateFormValuesExpression = String::default();
    let ref mut insertFormFormValuesExpression = String::default();
    let ref mut updateFormFormValuesExpression = String::default();

    let sqlScripts: Vec<_> = expressions[0].split(':').collect();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertProcessValues => {
                    *insertProcessValuesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdateProcessValues => {
                    *updateProcessValuesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertFormValues => {
                    *insertFormValuesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdateFormValues => {
                    *updateFormValuesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertFormFormValues => {
                    *insertFormFormValuesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdateFormFormValues => {
                    *updateFormFormValuesExpression = GetWriteExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    const MAX_RUNS: i32 = 5;
    const NEW: bool = false;
    const LOADING: bool = false;

    let mut hasErrors = false;
    let ref elements = CreateUserGroupIds(false, username, transaction).await?;
    let result = readPatientTable(CREATEDBY_COLUMN, elements, transaction).await?;
    let ref processes = readProcessTable(transaction).await?;

    let mut line = 1;
    let mut normalOutput = string_builder::Builder::default();
    let mut csvOutput = string_builder::Builder::default();

    normalOutput.append(format!(
        "{:<6}{:<7}{:<6}{:<10}{:<24}{:<48}{:<40}{:<70}{:<40}{:<40}{:<20}{:<128}{:<40}{:<40}{:<32}{:<32}\n{:-<580}",
        "Line",
        "Runs",
        "Mode",
        "PIZ",
        "Lastname",
        "Formname",
        "FormId",
        "Fieldname",
        "FieldId",
        "FormValueId",
        "FormValueType",
        "FormValue",
        "ProcessValueId",
        "CreatedBy (form value)",
        "CreatedAt (form value)",
        "ChangedAt (form value)",
        ""
    ));

    csvOutput.append(format!(
        "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"",
        "Line",
        "Runs",
        "Mode",
        "PIZ",
        "Lastname",
        "Formname",
        "FormId",
        "Fieldname",
        "FieldId",
        "FormValueId",
        "FormValueType",
        "FormValue",
        "ProcessValueId",
        "CreatedBy (form value)",
        "CreatedAt (form value)",
        "ChangedAt (form value)",
    ));

    for patient in result.iter() {
        let ref mut patientId = patient.id.clone();
        if !patientId.is_empty() {
            let expression = GetQueryExpression(
                &QueryType::QueryProcessValueIdByPatientIdResultData.to_string(),
            )
            .unwrap();
            let processValues = fetchDataAsync::<ProcessValueIdByPatientIdResultData>(
                &expression,
                &[patientId],
                transaction,
            )
            .await?;

            for runs in 0..MAX_RUNS {
                for processValue in processValues.iter() {
                    let ref mut processId = processValue.processId.clone();
                    let ref mut processValueId = processValue.id.clone();

                    let formlistExpression = GetQueryExpression(
                        &QueryType::QueryFormListByProcessIdResultData.to_string(),
                    )
                    .unwrap();
                    let formListResult = fetchDataAsync::<FormListResultData>(
                        &formlistExpression,
                        &[processId],
                        transaction,
                    )
                    .await?;

                    for formResult in formListResult.iter() {
                        let ref formId = formResult.form_id;
                        let formPosition = formResult.form_position;

                        let ref formValueData = FetchFormValueData(
                            NEW,
                            LOADING,
                            affectedRows,
                            formId,
                            formPosition,
                            userId,
                            processId,
                            patientId,
                            processValueId,
                            insertFormValuesExpression,
                            insertProcessValuesExpression,
                            updateProcessValuesExpression,
                            transaction,
                        )
                        .await?;

                        let running = runs + 1;
                        let ref formValueId = FetchFormValueId(formValueData);
                        let ref formValueCreatedBy = FetchFormValueCreatedBy(formValueData);
                        let ref formValueCreatedAt =
                            FetchFormValueCreatedAt(formValueData).to_string();
                        let ref formValueChangedAt =
                            FetchFormValueChangedAt(formValueData).to_string();

                        let params = format!(
                            "{};*;{}:{}:{}",
                            processValueId,
                            formId,
                            QueryType::QueryFormListByProcessIdResultData.to_string(),
                            QueryType::QueryFieldListResultData.to_string(),
                        );

                        let ref expressions = vec![params];

                        let mut formRepository = Box::new(CoreDataRepository::default());
                        let readResults = CreateFormFieldsByFormId(
                            processes,
                            expressions,
                            &mut formRepository,
                            transaction,
                        )
                        .await?;

                        if let Ok(json) = formRepository.to_json(true) {
                            let formsResult = serde_json::from_str::<Vec<Form>>(&json);
                            if let Ok(forms) = formsResult.as_ref() {
                                let form = forms.first().unwrap();

                                for (field, readFormValueOptions) in readResults.iter() {
                                    let mut correctedFormValue = readFormValueOptions
                                        .1
                                         .1
                                        .to_string()
                                        .trim_matches('\"')
                                        .to_string();
                                    correctedFormValue =
                                        correctedFormValue.trim_matches('\\').to_string();
                                    correctedFormValue =
                                        correctedFormValue.replace("\"", "").to_string();
                                    correctedFormValue =
                                        correctedFormValue.replace("\\", "").to_string();

                                    normalOutput.append(format!(
                                        "\n{:<6}{:<7}{:<6}{:<10}{:<24}{:<48}{:<40}{:70}{:<40}{:<40}{:<20}{:<128}{:<40}{:<40}{:<32}{:<32}",
                                        line,
                                        format!("({})", running),
                                        0,
                                        patient.primary_hospital_id.as_ref().unwrap(),
                                        patient.last_name.as_ref().unwrap(),
                                        form.form_name,
                                        formId,
                                        field.1,
                                        field.0,
                                        readFormValueOptions.0.as_ref().unwrap_or(&"NULL".to_string()),
                                        readFormValueOptions.1.0,
                                        readFormValueOptions.1.1.to_string(),
                                        processValueId,
                                        formValueCreatedBy,
                                        formValueCreatedAt,
                                        formValueChangedAt
                                    ));

                                    csvOutput.append(format!(
                                        "\n\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"",
                                        line,
                                        running,
                                        0,
                                        patient.primary_hospital_id.as_ref().unwrap(),
                                        patient.last_name.as_ref().unwrap(),
                                        form.form_name,
                                        formId,
                                        field.1,
                                        field.0,
                                        readFormValueOptions.0.as_ref().unwrap_or(&"NULL".to_string()),
                                        readFormValueOptions.1.0,
                                        correctedFormValue,
                                        processValueId,
                                        formValueCreatedBy,
                                        formValueCreatedAt,
                                        formValueChangedAt
                                    ));
                                }

                                let writeResults = InsertValues(
                                    LOADING, // Indicates if value inserting based on loader
                                    &mut hasErrors,
                                    form,
                                    userId,
                                    patientId,
                                    processValueId,
                                    formValueId,
                                    insertFormFormValuesExpression,
                                    affectedRows,
                                    transaction,
                                )
                                .await?;

                                for (field, writeFormValueOptions) in writeResults.iter() {
                                    let mut correctedFormValue = writeFormValueOptions
                                        .1
                                         .1
                                        .to_string()
                                        .trim_matches('\"')
                                        .to_string();
                                    correctedFormValue =
                                        correctedFormValue.trim_matches('\\').to_string();
                                    correctedFormValue =
                                        correctedFormValue.replace("\"", "").to_string();
                                    correctedFormValue =
                                        correctedFormValue.replace("\\", "").to_string();

                                    normalOutput.append(format!(
                                        "\n{:<6}{:<7}{:<6}{:<10}{:<24}{:<48}{:<40}{:<70}{:<40}{:<40}{:<20}{:<128}{:<40}{:<40}{:<32}{:<32}",
                                        line,
                                        format!("({})", running),
                                        1,
                                        patient.primary_hospital_id.as_ref().unwrap(),
                                        patient.last_name.as_ref().unwrap(),
                                        form.form_name,
                                        formId,
                                        field.1,
                                        field.0,
                                        writeFormValueOptions.0.as_ref().unwrap_or(&"NULL".to_string()),
                                        writeFormValueOptions.1.0,
                                        writeFormValueOptions.1.1.to_string(),
                                        processValueId,
                                        formValueCreatedBy,
                                        formValueCreatedAt,
                                        formValueChangedAt
                                    ));

                                    csvOutput.append(format!(
                                        "\n\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"",
                                        line,
                                        running,
                                        1,
                                        patient.primary_hospital_id.as_ref().unwrap(),
                                        patient.last_name.as_ref().unwrap(),
                                        form.form_name,
                                        formId,
                                        field.1,
                                        field.0,
                                        writeFormValueOptions.0.as_ref().unwrap_or(&"NULL".to_string()),
                                        writeFormValueOptions.1.0,
                                        correctedFormValue,
                                        processValueId,
                                        formValueCreatedBy,
                                        formValueCreatedAt,
                                        formValueChangedAt
                                    ));
                                }

                                Common::Logging::Logger::Log::Dump(
                                    "#{} - generate read/write output to debug purposes by piz {} on run ({})",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    log::LevelFilter::Info,
                                    &[
                                        &line.to_string(),
                                        patient.primary_hospital_id.as_ref().unwrap(),
                                        &running.to_string(),
                                    ],
                                );

                                line += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    normalOutput.append(format!("\n{:-<580}\n", ""));

    let _ = writefilefromstring(
        &format!("{}/log/allpatientsdebug.dat", getHomeDir()),
        normalOutput.string().as_ref().unwrap(),
    );

    let _ = writefilefromstring(
        &format!("{}/log/allpatientsdebug.csv", getHomeDir()),
        csvOutput.string().as_ref().unwrap(),
    );

    Ok(*affectedRows)
}
