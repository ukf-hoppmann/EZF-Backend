use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{users::DBUser, KindOfFieldType, Scheme::FormValueIdResultData},
};
use base64::{engine::general_purpose, Engine};
use uuid::Uuid;
use welds::{
    connections::{mssql::MssqlClient, ExecuteResult},
    WeldsError,
};
use Common::Database::MsSql::ConnectionFactory::{executeScript, fetchData};
use Entities::{
    Data::Result::ResultData, Repositories::ResultDataRepository::ResultDataRepository,
};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) fn InsertOrUpdateForm(
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    connector: &mut MssqlClient,
) -> anyhow::Result<ExecuteResult, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        connector,
    )?;

    let userId = user.first().unwrap().id.clone();
    let mut result = ExecuteResult::new(0);
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    let mut formvaluesExpression = String::default();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertOrUpdateFormValues => {
                    formvaluesExpression = GetWriteExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let paramStr = first.0.trim().to_string();
    let params: Vec<_> = paramStr.split(';').collect();
    if 3 == params.len() {
        let patientId = params[0].trim().to_lowercase().to_string();
        let processId = params[1].trim().to_lowercase().to_string();
        let encodedJson = general_purpose::STANDARD.decode(&params[2].to_string());
        if let Ok(decodedJson) = encodedJson {
            let json = String::from_utf8(decodedJson).unwrap();

            let formResult = serde_json::from_str::<Entities::Data::PatientProcess::Form>(&json);
            if let Ok(form) = formResult {
                result = executeScript(
                    &formvaluesExpression,
                    &[&processId, &form.form_id, &patientId, &userId],
                    connector,
                )?;

                // get the form value id of the form values mapping table
                let expression =
                    GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string()).unwrap();
                let formValueIdResult = fetchData::<FormValueIdResultData>(
                    &expression,
                    &[&patientId, &form.form_id],
                    connector,
                )?;

                let form_value_id = formValueIdResult.first().unwrap().id.clone();

                let fields = form.form_fields.unwrap();
                for field in fields.iter() {
                    let fieldEnumTypeResult =
                        field.field_type.to_uppercase().parse::<KindOfFieldType>();
                    if let Ok(fieldEnumType) = fieldEnumTypeResult {
                        match fieldEnumType {
                            KindOfFieldType::ENUM => {}
                            KindOfFieldType::STR => {}
                            KindOfFieldType::INTEGER => {}
                            KindOfFieldType::DATE => {}
                            KindOfFieldType::DATETIME => {}
                            KindOfFieldType::BOOL => {}
                            KindOfFieldType::FLOAT => {
                                // field.field_value =
                                //     serde_json::Value::from(value.float_value.unwrap())
                            }

                            _ => unreachable!(),
                        }
                    }
                }
                let res = Box::new(ResultData {
                    id: Uuid::default(),
                    result: format!("{} rows affected.", result.rows_affected()),
                });

                repository.result = Some(res);
            } else {
                let res = Box::new(ResultData {
                    id: Uuid::default(),
                    result: formResult.err().unwrap().to_string(),
                });

                repository.result = Some(res);
            }
        } else {
            let res = Box::new(ResultData {
                id: Uuid::default(),
                result: encodedJson.err().unwrap().to_string(),
            });

            repository.result = Some(res);
        }
    }

    Ok(result)
}
