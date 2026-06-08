use crate::{
    DataAccess::SqlAssets::get_query_expression,
    InternalData::{ KindOfFieldType, Scheme::UniqueFieldValuesOption },
};
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetUniqueFieldValues(
    fieldId: &str,
    connector: &dyn Client
) -> anyhow::Result<Option<Vec<Value>>, WeldsError> {
    let option_name = crate::InternalData::KindOfOptionType::UNIQUE_FIELDVALUE
        .to_string()
        .to_lowercase();

    let expression = get_query_expression(QueryType::QueryUniqueValuesOptionResultData)?;
    let valueVec = fetchDataAsync::<UniqueFieldValuesOption>(
        &expression,
        &[&fieldId.to_string(), &option_name],
        connector
    ).await?;

    if !valueVec.is_empty() {
        let mut result = Vec::default();
        for field_result in &valueVec {
            let field_type = field_result.fieldType
                .to_uppercase()
                .parse::<KindOfFieldType>()
                .map_err(|_| WeldsError::RowNowFound)?;

            let v = match field_type {
                KindOfFieldType::Unknown | KindOfFieldType::FORM => { Value::Null }
                KindOfFieldType::ENUM => { Value::String(field_result.uniqueValue.clone()) }
                KindOfFieldType::STR => { Value::String(field_result.uniqueValue.clone()) }
                KindOfFieldType::BOOL => {
                    Value::Bool(
                        field_result.uniqueValue
                            .parse::<bool>()
                            .map_err(|_| WeldsError::RowNowFound)?
                    )
                }
                KindOfFieldType::INTEGER => {
                    Value::from(
                        field_result.uniqueValue
                            .parse::<i64>()
                            .map_err(|_| WeldsError::RowNowFound)?
                    )
                }
                KindOfFieldType::FLOAT => {
                    Value::from(
                        field_result.uniqueValue
                            .parse::<f64>()
                            .map_err(|_| WeldsError::RowNowFound)?
                    )
                }
                KindOfFieldType::DATE => {
                    if
                        let Ok(date_time) = chrono::NaiveDateTime::parse_from_str(
                            field_result.uniqueValue.as_str(),
                            "%Y-%m-%d %H:%M:%S"
                        )
                    {
                        Value::from(date_time.date().to_string())
                    } else {
                        Value::Null
                    }
                }
                KindOfFieldType::DATETIME => {
                    if
                        let Ok(date_time) = chrono::NaiveDateTime::parse_from_str(
                            field_result.uniqueValue.as_str(),
                            "%Y-%m-%d"
                        )
                    {
                        Value::from(date_time.to_string())
                    } else {
                        Value::Null
                    }
                }
            };

            if v != Value::Null {
                result.push(v);
            }
        }

        if !result.is_empty() {
            return Ok(Some(result));
        }
    }

    Ok(None)
}
