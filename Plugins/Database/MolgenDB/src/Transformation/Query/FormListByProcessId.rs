/// Asynchronously creates a list of forms for a given process ID and populates the provided repository with the process and its associated forms.
///
/// # Arguments
///
/// * `processes` - A reference to a vector of `DbState<DBProcess>` representing the available processes.
/// * `expressions` - A reference to a vector of strings containing SQL query expressions used to fetch form and field data.
/// * `repository` - A mutable reference to a boxed `CoreDataRepository` where the resulting process and forms will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait, used for executing queries.
///
/// # Returns
///
/// Returns `Ok(())` if the operation is successful, or a `WeldsError` wrapped in an `anyhow::Result` if an error occurs.
///
/// # Errors
///
/// Returns an error if any of the database queries fail, if the process cannot be found, or if the input parameters are invalid.
///
/// # Example
///
/// ```ignore
/// let result = CreateFormlistByProcessId(&processes, &expressions, &mut repository, connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        process::DBProcess,
        Scheme::{FieldListResultData, FormListByProcessIdResultData, ProcessValueIdResultData},
    },
};
use serde_json::Value;
use welds::{state::DbState, Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::{FieldCore::Field, FormCore::Form, ProcessCore::Process},
    Interfaces::IData::IData,
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

async fn CreateForms(
    expression: &str,
    formListResult: &Vec<DbState<FormListByProcessIdResultData>>,
    includeInactives: bool,
    connector: &dyn Client,
) -> anyhow::Result<Vec<Form>, WeldsError> {
    let mut forms = Vec::default();
    for formResult in formListResult.iter() {
        let fieldListResult = fetchDataAsync::<FieldListResultData>(
            expression,
            &[&includeInactives, &formResult.form_id],
            connector,
        )
        .await?;
        let mut form = Form::default();
        form.form_id = Some(formResult.form_id.clone());
        form.form_name = formResult.form_name.clone();
        form.form_label = Some(formResult.form_label.clone());
        form.form_position = formResult.form_position;
        form.active = Some(formResult.active);
        let mut fields = Vec::default();
        for fieldResult in fieldListResult.iter() {
            let mut field = Field::default();
            field.field_id = Some(fieldResult.id.clone());
            field.field_name = fieldResult.field_name.clone();
            field.field_label = Some(fieldResult.field_label.clone());
            field.field_type = fieldResult.field_type.clone();
            field.field_order = Some(fieldResult.field_order);
            field.active = Some(fieldResult.active);
            field.field_mandatory = Some(fieldResult.field_mandatory);
            fields.push(field);
        }
        form.form_fields = Some(fields);
        forms.push(form);
    }

    Ok(forms)
}

pub(crate) async fn CreateFormlistByProcessId(
    processes: &Vec<DbState<DBProcess>>,
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let parameter = first.1.split_once(':');
    let sqlScripts: Vec<_> = parameter.as_ref().unwrap().1.split(':').collect();
    let includeInactives = parameter
        .as_ref()
        .unwrap()
        .0
        .contains(true.to_string().as_str());

    let mut formlistExpression = String::default();
    let mut fieldlistExpression = String::default();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<QueryType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                QueryType::QueryFormListByProcessIdResultData => {
                    formlistExpression = GetQueryExpression(expression).unwrap();
                }
                QueryType::QueryFieldListResultData => {
                    fieldlistExpression = GetQueryExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let params: Vec<_> = first.0.split(';').collect();
    if 2 == params.len() {
        let processValueId = params[0].to_lowercase().trim().to_string();
        let mut processId = params[1].to_lowercase().trim().to_string();

        let processInterface: Box<dyn IData>;
        let mut process = Box::new(Process::default());

        if processValueId != "*" {
            let expression =
                GetQueryExpression(&QueryType::QueryProcessValueIdResultData.to_string()).unwrap();
            let processValues = fetchDataAsync::<ProcessValueIdResultData>(
                &expression,
                &[&processValueId],
                connector,
            )
            .await?;

            if !processValues.is_empty() {
                let processValue = processValues.first().unwrap();
                process.process_value_id = Some(processValue.id.clone());
                process.current_step = Some(processValue.currentStep);
                process.active = Some(processValue.active);
                process.created_at = Value::from(processValue.createdAt.to_string());
                processId = processValue.processId.clone();
            }
        } else {
            process.current_step = Some(1);
        }

        let foundProcessOption = processes.iter().enumerate().find(|s| s.1.id.eq(&processId));
        if let Some(foundProcess) = foundProcessOption {
            process.process_id = Some(processId.clone());
            process.active = Some(foundProcess.1.active);
            process.process_name = foundProcess.1.process_name.clone();
        }

        let formListResult = fetchDataAsync::<FormListByProcessIdResultData>(
            &formlistExpression,
            &[&includeInactives, &processId],
            connector,
        )
        .await?;

        let forms = CreateForms(
            &fieldlistExpression,
            &formListResult,
            includeInactives,
            connector,
        )
        .await?;
        process.forms = Some(forms);
        processInterface = process;
        repository.molgenDbData.push(processInterface);
        return Ok(());
    }

    Err(WeldsError::RowNowFound)
}
