use crate::{
    DataAccess::{ProcessReader::PatientReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{
        process::DBProcess,
        KindOfFieldType,
        Scheme::{EnumOptionsResult, FieldListResult, FormListResult, ValueResult},
    },
};
use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Entities::{
    Data::PatientProcess::{Field, Form},
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

pub(crate) fn CreateFormFieldsByFormId(
    expressions: &Vec<String>,
    repository: &mut Box<CoreDataRepository>,
    connector: &mut MssqlClient,
) -> anyhow::Result<Vec<DbState<DBProcess>>, WeldsError> {
    let processes = async_std::task::block_on(async {
        let result = readProcessTable(connector).await;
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
                QueryType::QueryPatientProcessForm => {
                    formlistExpression = GetQueryExpression(expression).unwrap();
                }
                QueryType::QueryPatientProcessFormFields => {
                    fieldlistExpression = GetQueryExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let ids = first.0.to_lowercase().trim().to_string();
    let identifierOption = ids.split_once(';');
    if let Some(identifier) = identifierOption.as_ref() {
        let processId = identifier.0.trim().to_string();
        let formId = identifier.1.trim().to_string();

        let foundProcessOption = processes.iter().enumerate().find(|s| *s.1.id == processId);
        if let Some(foundProcess) = foundProcessOption {
            let formListResult =
                fetchData::<FormListResult>(&formlistExpression, &[&foundProcess.1.id], connector)?;

            let foundFormOption = formListResult
                .iter()
                .enumerate()
                .find(|s| *s.1.form_id == formId);
            if let Some(foundForm) = foundFormOption {
                let mut form = Box::new(Form::default());
                form.form_id = foundForm.1.id.clone();
                form.form_name = foundForm.1.form_name.clone();
                form.form_position = foundForm.1.form_position;
                let mut fields = Vec::default();
                let fieldListResult =
                    fetchData::<FieldListResult>(&fieldlistExpression, &[&formId], connector)?;
                for fieldResult in fieldListResult.iter() {
                    let mut field = Field::default();
                    field.field_id = fieldResult.id.clone();
                    field.field_name = fieldResult.field_name.clone();
                    field.field_type = fieldResult.field_type.clone();
                    field.field_order = fieldResult.field_order;
                    field.field_mandatory = fieldResult.field_manatory;
                    let fieldEnumTypeResult =
                        field.field_type.to_uppercase().parse::<KindOfFieldType>();
                    if let Ok(fieldEnumType) = fieldEnumTypeResult {
                        match fieldEnumType {
                            KindOfFieldType::ENUM => {
                                // GKO this must be implemented with real enumerations
                                let expression = GetQueryExpression(
                                    &QueryType::QueryEnumOptionsList.to_string(),
                                )
                                .unwrap();
                                let enumOptionsResult = fetchData::<EnumOptionsResult>(
                                    &expression,
                                    &[&formId],
                                    connector,
                                )?;
                                field.enum_values = Some(
                                    enumOptionsResult
                                        .iter()
                                        .enumerate()
                                        .map(|s| s.1.enum_option.clone())
                                        .collect::<Vec<String>>(),
                                );
                            }
                            _ => {
                                let expression =
                                    GetQueryExpression(&QueryType::QueryValue.to_string()).unwrap();
                                let valueResult = fetchData::<ValueResult>(
                                    &expression,
                                    &[&field.field_id, &formId, &processId],
                                    connector,
                                );
                                if let Ok(value) = valueResult.as_ref() {
                                    if !value.is_empty() {
                                        let value = value.first().unwrap();
                                        match fieldEnumType {
                                            KindOfFieldType::STR => {
                                                field.field_value = serde_json::Value::from(
                                                    value.text_value.as_ref().unwrap().clone(),
                                                )
                                            }
                                            KindOfFieldType::INTEGER => {
                                                field.field_value = serde_json::Value::from(
                                                    value.float_value.unwrap() as i32,
                                                )
                                            }
                                            KindOfFieldType::DATE => {
                                                field.field_value = serde_json::Value::from(
                                                    value.dtstart.unwrap().date().to_string(),
                                                );
                                            }
                                            KindOfFieldType::DATETIME => {
                                                field.field_value = serde_json::Value::from(
                                                    value.dtstart.unwrap().to_string(),
                                                );
                                            }
                                            KindOfFieldType::BOOL => {
                                                field.field_value = serde_json::Value::from(
                                                    value.bool_value.unwrap(),
                                                );
                                            }
                                            KindOfFieldType::FLOAT => {
                                                field.field_value = serde_json::Value::from(
                                                    value.float_value.unwrap(),
                                                )
                                            }
                                            _ => unreachable!(),
                                        }
                                    }
                                }
                            }
                        }
                    }
                    fields.push(field);
                }

                form.form_fields = Some(fields);
                repository.molgenDbData.push(form);
            }
        }
    }

    Ok(processes)
}
