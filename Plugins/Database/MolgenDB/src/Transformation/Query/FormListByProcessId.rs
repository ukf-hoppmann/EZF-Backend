//! This module provides functionality for querying form lists by process ID.
//!
//! It imports necessary data access and internal data structures, including:
//! - `readProcessTable` for reading process table data
//! - `GetQueryExpression` for obtaining SQL query expressions
//! - Data structures such as `DBProcess`, `DBUser`, `FieldListResultData`, `FormListResultData`, and `ProcessValueIdResultData`
//!
//! These imports are used to facilitate transformation and querying operations related to forms and processes in the MolgenDB plugin.
use crate::{
    DataAccess::{ProcessReader::ProcessReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{
        process::DBProcess,
        Scheme::{FieldListResultData, FormListResultData, ProcessValueIdResultData},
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
    formListResult: &Vec<DbState<FormListResultData>>,
    connector: &dyn Client,
) -> anyhow::Result<Vec<Form>, WeldsError> {
    let mut forms = Vec::default();
    for formResult in formListResult.iter() {
        let fieldListResult =
            fetchDataAsync::<FieldListResultData>(expression, &[&formResult.form_id], connector)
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
            field.field_mandatory = Some(fieldResult.field_manatory);
            fields.push(field);
        }
        form.form_fields = Some(fields);
        forms.push(form);
    }

    Ok(forms)
}

pub(crate) async fn CreateFormlistByProcessId(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<Vec<DbState<DBProcess>>, WeldsError> {
    let processes = readProcessTable(connector).await?;

    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    let mut formlistExpression = String::default();
    let mut fieldlistExpression = String::default();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<QueryType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                QueryType::QueryFormListResultData => {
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
            process.active = foundProcess.1.active;
            process.process_name = foundProcess.1.process_name.as_ref().unwrap().clone();
        }

        let formListResult =
            fetchDataAsync::<FormListResultData>(&formlistExpression, &[&processId], connector)
                .await?;

        let forms = CreateForms(&fieldlistExpression, &formListResult, connector).await?;
        process.forms = Some(forms);
        processInterface = process;
        repository.molgenDbData.push(processInterface);
        return Ok(processes);
    }

    Err(WeldsError::RowNowFound)
}
