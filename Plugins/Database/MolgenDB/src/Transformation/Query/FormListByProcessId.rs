use crate::{
    DataAccess::{ProcessReader::PatientReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{
        process::DBProcess,
        users::DBUser,
        Scheme::{FieldListResultData, FormListResultData},
    },
};
use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Entities::{
    Data::PatientProcess::{Field, Form, Process},
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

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

    let processId = first.0.to_lowercase().trim().to_string();
    let foundProcessOption = processes.iter().enumerate().find(|s| *s.1.id == processId);
    if let Some(foundProcess) = foundProcessOption {
        let formListResult = fetchData::<FormListResultData>(
            &formlistExpression,
            &[&processId, &userId],
            connector,
        )?;
        let mut process = Box::new(Process::default());
        process.process_id = foundProcess.1.id.clone();
        process.process_name = foundProcess.1.process_name.as_ref().unwrap().clone();
        let mut forms = Vec::default();
        for formResult in formListResult.iter() {
            let fieldListResult = fetchData::<FieldListResultData>(
                &fieldlistExpression,
                &[&formResult.form_id, &userId],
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

        process.forms = Some(forms);
        repository.molgenDbData.push(process);
    }

    Ok(processes)
}
