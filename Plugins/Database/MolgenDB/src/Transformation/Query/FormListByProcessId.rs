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
        users::DBUser,
        Scheme::{FieldListResultData, FormListResultData, ProcessValueIdResultData},
    },
};
use serde_json::Value;
use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Entities::{
    Data::{
        FormData::{Field, Form},
        ProcessCore::Process,
    },
    Interfaces::IData::IData,
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

fn CreateForms(
    expression: &str,
    userId: &str,
    formListResult: &Vec<DbState<FormListResultData>>,
    connector: &mut MssqlClient,
) -> anyhow::Result<Vec<Form>, WeldsError> {
    let mut forms = Vec::default();
    for formResult in formListResult.iter() {
        let fieldListResult = fetchData::<FieldListResultData>(
            expression,
            &[&formResult.form_id, &userId.to_string()],
            connector,
        )?;
        let mut form = Form::default();
        form.form_id = formResult.form_id.clone();
        form.form_name = formResult.form_name.clone();
        form.form_position = formResult.form_position;
        let mut fields = Vec::default();
        for fieldResult in fieldListResult.iter() {
            let mut field = Field::default();
            field.field_id = fieldResult.id.clone();
            field.field_name = fieldResult.field_name.clone();
            field.field_type = fieldResult.field_type.clone();
            field.field_order = fieldResult.field_order;
            field.field_mandatory = fieldResult.field_manatory;
            fields.push(field);
        }
        form.form_fields = Some(fields);
        forms.push(form);
    }

    Ok(forms)
}

pub(crate) fn CreateFormlistByProcessId(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &mut MssqlClient,
) -> anyhow::Result<Vec<DbState<DBProcess>>, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        connector,
    )?;

    let userId = user.first().unwrap().id.clone();
    let processes = async_std::task::block_on(async {
        let result = readProcessTable(&userId, connector).await;
        result
    })?;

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
            let processValues = fetchData::<ProcessValueIdResultData>(
                &expression,
                &[&processValueId, &userId],
                connector,
            )?;

            if !processValues.is_empty() {
                let processValue = processValues.first().unwrap();
                process.process_value_id = Some(processValue.id.clone());
                process.created_at = Value::from(processValue.createdAt.to_string());
                processId = processValue.processId.clone();
            }
        }

        let foundProcessOption = processes.iter().enumerate().find(|s| s.1.id.eq(&processId));
        if let Some(foundProcess) = foundProcessOption {
            process.process_id = processId.clone();
            process.process_name = foundProcess.1.process_name.as_ref().unwrap().clone();
        }

        let formListResult = fetchData::<FormListResultData>(
            &formlistExpression,
            &[&processId, &userId],
            connector,
        )?;

        let forms = CreateForms(&fieldlistExpression, &userId, &formListResult, connector)?;
        process.forms = Some(forms);
        processInterface = process;
        repository.molgenDbData.push(processInterface);
        return Ok(processes);
    }

    Err(WeldsError::RowNowFound)
}
