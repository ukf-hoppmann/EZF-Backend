use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{users::DBUser, Scheme::PatientResultData},
};
use base64::{engine::general_purpose, Engine};
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::{executeAsync, fetchData, fetchDataAsync};
use Entities::Data::PatientCore::{PatientCore, Sex};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) async fn InsertOrUpdatePatient(
    expressions: &Vec<String>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        transaction,
    )?;

    let ref userId = user.first().unwrap().id;

    let ref mut affectedRows = 0;
    let ref mut insertPatientExpression = String::default();
    let ref mut insertPatientIdentifierExpression = String::default();

    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertPatient => {
                    *insertPatientExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertPatientIdentifier => {
                    *insertPatientIdentifierExpression = GetWriteExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let param = first.0.trim().to_string();
    let encodedJson = general_purpose::STANDARD.decode(&param);
    if let Ok(decodedJson) = encodedJson {
        let json = String::from_utf8(decodedJson).unwrap();
        let mut patientResult = serde_json::from_str::<PatientCore>(&json);
        if let Ok(patient) = patientResult.as_mut() {
            let sex;
            match patient.sex {
                Sex::Male => sex = "m".to_string(),
                Sex::Female => sex = "f".to_string(),
                _ => unreachable!(),
            }
            if let Some(dateStr) = patient.birth_date.as_str() {
                let valueResult = chrono::NaiveDate::parse_from_str(dateStr, "%Y-%m-%d");
                if let Ok(date) = valueResult.as_ref() {
                    let transactionResult = executeAsync(
                        insertPatientExpression,
                        &[&patient.first_name, &patient.last_name, date, &sex, userId],
                        transaction,
                    )
                    .await?;
                    *affectedRows += transactionResult.rows_affected();
                    let expression =
                        GetQueryExpression(&QueryType::QueryPatientResultData.to_string()).unwrap();
                    let patients = fetchDataAsync::<PatientResultData>(
                        &expression,
                        &[&patient.first_name, &patient.last_name, date, &sex],
                        transaction,
                    )
                    .await?;
                    patient.id = Some(patients.first().unwrap().id.clone());
                    for identifier in patient.identifiers.iter() {
                        let transactionResult = executeAsync(
                            insertPatientIdentifierExpression,
                            &[
                                &patient.id,
                                &identifier.identifierType,
                                &identifier.value,
                                userId,
                            ],
                            transaction,
                        )
                        .await?;
                        *affectedRows += transactionResult.rows_affected();
                    }
                }
            }
        }
    }

    Ok(*affectedRows)
}
