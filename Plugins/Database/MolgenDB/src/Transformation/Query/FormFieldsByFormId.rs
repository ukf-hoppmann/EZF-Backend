use crate::{
    DataAccess::{ProcessReader::PatientReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{
        process::DBProcess,
        users::DBUser,
        KindOfFieldType,
        Scheme::{
            BooleanValueResultData, DatetimeValueResultData, EnumOptionResultData,
            EnumOptionsResultData, FieldListResultData, FormListResultData, NumberValueResultData,
            TextValueResultData,
        },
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
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        connector,
    )?;

    let userId = user.first().unwrap().id.clone();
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

    let mut patientId = String::default();
    let mut processId = String::default();
    let mut formId = String::default();

    let paramStr = first.0.to_lowercase().trim().to_string();
    let params: Vec<_> = paramStr.split(';').collect();
    if 3 == params.len() {
        patientId = params[0].trim().to_lowercase().to_string();
        processId = params[1].trim().to_lowercase().to_string();
        formId = params[2].trim().to_lowercase().to_string();
    }

    let foundProcessOption = processes.iter().enumerate().find(|s| *s.1.id == processId);
    if let Some(foundProcess) = foundProcessOption {
        let formListResult =
            fetchData::<FormListResultData>(&formlistExpression, &[&foundProcess.1.id], connector)?;

        let foundFormOption = formListResult
            .iter()
            .enumerate()
            .find(|s| *s.1.form_id == formId);
        if let Some(foundForm) = foundFormOption {
            let mut form = Box::new(Form::default());
            form.form_id = foundForm.1.form_id.clone();
            form.form_name = foundForm.1.form_name.clone();
            form.form_position = foundForm.1.form_position;
            let mut fields = Vec::default();
            let fieldListResult =
                fetchData::<FieldListResultData>(&fieldlistExpression, &[&formId], connector)?;

            // let mut form_value_id = String::default();
            // if patientId != "*" {
            //     let expression =
            //         GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string()).unwrap();
            //     let formValueIdResult = fetchData::<FormValueIdResultData>(
            //         &expression,
            //         &[&patientId, &form.form_id, &processId],
            //         connector,
            //     );

            //     if let Ok(formValueId) = formValueIdResult.as_ref() {
            //         form_value_id = formValueId.first().unwrap().id.clone();
            //     }
            // }

            for fieldResult in fieldListResult.iter() {
                let mut field = Field::default();
                field.field_id = fieldResult.id.clone();
                field.field_name = fieldResult.field_name.clone();
                field.field_type = fieldResult.field_type.clone();
                field.field_order = fieldResult.field_order;
                field.field_mandatory = fieldResult.field_manatory;
                let fieldEnumTypeResult =
                    field.field_type.to_uppercase().parse::<KindOfFieldType>();
                let fieldEnumType = fieldEnumTypeResult.unwrap();
                if KindOfFieldType::ENUM == fieldEnumType {
                    let expression =
                        GetQueryExpression(&QueryType::QueryEnumOptionsResultData.to_string())
                            .unwrap();
                    let enumOptionsResult = fetchData::<EnumOptionsResultData>(
                        &expression,
                        &[&formId, &field.field_id],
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

                if patientId != "*" {
                    match fieldEnumType {
                        KindOfFieldType::ENUM => {
                            let expression = GetQueryExpression(
                                &QueryType::QueryEnumOptionResultData.to_string(),
                            )
                            .unwrap();
                            let enumOptionResult = fetchData::<EnumOptionResultData>(
                                &expression,
                                &[
                                    &field.field_id,
                                    &patientId,
                                    &processId,
                                    &form.form_id,
                                    &userId,
                                ],
                                connector,
                            );
                            if let Ok(enumOptionVec) = enumOptionResult.as_ref() {
                                if !enumOptionVec.is_empty() {
                                    let enumOption = enumOptionVec.first().unwrap();
                                    field.field_value =
                                        serde_json::Value::from(enumOption.option.clone());
                                }
                            }
                        }
                        KindOfFieldType::STR => {
                            let expression = GetQueryExpression(
                                &QueryType::QueryTextValueResultData.to_string(),
                            )
                            .unwrap();
                            let valueResult = fetchData::<TextValueResultData>(
                                &expression,
                                &[&field.field_id, &patientId, &processId, &form.form_id],
                                connector,
                            );
                            if let Ok(valueVec) = valueResult.as_ref() {
                                let value = valueVec.first().unwrap();
                                field.field_value = serde_json::Value::from(value.value.clone());
                            }
                        }
                        KindOfFieldType::INTEGER => {
                            let expression = GetQueryExpression(
                                &QueryType::QueryNumberValueResultData.to_string(),
                            )
                            .unwrap();
                            let valueResult = fetchData::<NumberValueResultData>(
                                &expression,
                                &[&field.field_id, &patientId, &processId, &form.form_id],
                                connector,
                            );
                            if let Ok(valueVec) = valueResult.as_ref() {
                                let value = valueVec.first().unwrap();
                                if let Some(val) = value.value {
                                    field.field_value = serde_json::Value::from(val as i64);
                                } else {
                                    field.field_value = serde_json::Value::Null;
                                }
                            }
                        }
                        KindOfFieldType::DATE => {
                            let expression = GetQueryExpression(
                                &QueryType::QueryDatetimeValueResultData.to_string(),
                            )
                            .unwrap();
                            let valueResult = fetchData::<DatetimeValueResultData>(
                                &expression,
                                &[&field.field_id, &patientId, &processId, &form.form_id],
                                connector,
                            );
                            if let Ok(valueVec) = valueResult.as_ref() {
                                let value = valueVec.first().unwrap();
                                if let Some(timestamp) = value.timestamp {
                                    field.field_value =
                                        serde_json::Value::from(timestamp.date().to_string());
                                } else {
                                    field.field_value = serde_json::Value::Null;
                                }
                            } else {
                                println!("GKO {:?}", valueResult.err().unwrap().to_string());
                            }
                        }
                        KindOfFieldType::DATETIME => {
                            let expression = GetQueryExpression(
                                &QueryType::QueryDatetimeValueResultData.to_string(),
                            )
                            .unwrap();
                            let valueResult = fetchData::<DatetimeValueResultData>(
                                &expression,
                                &[&field.field_id, &patientId, &processId, &form.form_id],
                                connector,
                            );
                            if let Ok(valueVec) = valueResult.as_ref() {
                                let value = valueVec.first().unwrap();
                                if let Some(timestamp) = value.timestamp {
                                    field.field_value =
                                        serde_json::Value::from(timestamp.to_string());
                                } else {
                                    field.field_value = serde_json::Value::Null;
                                }
                            }
                        }
                        KindOfFieldType::BOOL => {
                            let expression = GetQueryExpression(
                                &QueryType::QueryBooleanValueResultData.to_string(),
                            )
                            .unwrap();
                            let valueResult = fetchData::<BooleanValueResultData>(
                                &expression,
                                &[&field.field_id, &patientId, &processId, &form.form_id],
                                connector,
                            );
                            if let Ok(valueVec) = valueResult.as_ref() {
                                let value = valueVec.first().unwrap();
                                if let Some(val) = value.value {
                                    field.field_value = serde_json::Value::from(val);
                                } else {
                                    field.field_value = serde_json::Value::Null;
                                }
                            }
                        }
                        KindOfFieldType::FLOAT => {
                            let expression = GetQueryExpression(
                                &QueryType::QueryNumberValueResultData.to_string(),
                            )
                            .unwrap();
                            let numberValueResult = fetchData::<NumberValueResultData>(
                                &expression,
                                &[&field.field_id, &patientId, &processId, &form.form_id],
                                connector,
                            );
                            if let Ok(numberValueVec) = numberValueResult.as_ref() {
                                let numberValue = numberValueVec.first().unwrap();
                                if let Some(val) = numberValue.value {
                                    field.field_value = serde_json::Value::from(val as f64);
                                } else {
                                    field.field_value = serde_json::Value::Null;
                                }
                            }
                        }
                        _ => unreachable!(),
                    }
                }

                fields.push(field);
            }

            form.form_fields = Some(fields);
            repository.molgenDbData.push(form);
        }
    }

    Ok(processes)
}
