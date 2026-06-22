use Entities::{
    Data::FieldExtensions::FieldExtensions,
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;
use base64::{ Engine, engine::general_purpose };
use serde_json::Value;
use welds::{ Client, WeldsError };
use crate::{
    DataAccess::SqlAssets::get_query_expression,
    InternalData::KindOfOptionType,
    Transformation::Query::row_not_found,
};

struct ParsedExpression {
    expression: String,
    form_id: String,
    field_id: String,
    option_names: Vec<String>,
    process_value_id: String,
    value: Option<String>,
}

fn resolve_to_script(expression: &str) -> Result<String, WeldsError> {
    let result = match expression.parse::<QueryType>() {
        Ok(q_type) => {
            let result = match q_type {
                QueryType::QueryUniqueValuesOptionResultData => get_query_expression(q_type)?,
                _ => String::default(),
            };
            result
        }
        _ => {
            return Err(
                WeldsError::Other(
                    std::io::Error
                        ::new(
                            std::io::ErrorKind::InvalidData,
                            format!("Failed to parse query type from script: {}", expression)
                        )
                        .into()
                )
            );
        }
    };

    Ok(result)
}

fn parse_expression(expressions: &[String]) -> Result<ParsedExpression, WeldsError> {
    let first_expression = expressions.first().ok_or_else(row_not_found)?;

    let (left_part, expression) = first_expression.split_once(':').ok_or_else(row_not_found)?;

    let params: Vec<_> = left_part.split(';').map(str::trim).collect();

    let [form_id, field_id, option_names_part, value_part, process_value_id_part]: [
        &str;
        5
    ] = params.try_into().map_err(|_| row_not_found())?;

    let option_names: Vec<String> = option_names_part
        .split(',')
        .map(str::trim)
        .into_iter()
        .map(|e| { e.to_lowercase() })
        .collect();

    let process_value_id = if process_value_id_part.eq("*") {
        "00000000-0000-0000-0000-000000000000".to_string()
    } else {
        process_value_id_part.to_string()
    };

    let value = if value_part.eq("*") {
        None
    } else {
        let value = String::from_utf8(
            general_purpose::URL_SAFE_NO_PAD
                .decode(value_part)
                .map_err(|err| {
                    WeldsError::InsertFailed(
                        format!(
                            "Failed to decode base64 value {} form rest API: {}",
                            value_part,
                            err
                        )
                    )
                })?
        ).map_err(|err| {
            WeldsError::InsertFailed(
                format!("Decoded form rest API value is not valid UTF-8: {}", err)
            )
        })?;
        Some(value)
    };

    Ok(ParsedExpression {
        expression: expression.to_string(),
        form_id: form_id.to_string(),
        field_id: field_id.to_string(),
        option_names,
        process_value_id,
        value,
    })
}

pub(crate) async fn create_field_externsions(
    expressions: &[String],
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client
) -> anyhow::Result<(), WeldsError> {
    let parsed = parse_expression(expressions)?;
    let sql_expression = resolve_to_script(&parsed.expression)?;

    let mut has_extensions = false;
    let mut field_extensions = Box::new(FieldExtensions::default());

    for option_name in parsed.option_names.iter() {
        let option = option_name
            .to_uppercase()
            .parse::<KindOfOptionType>()
            .map_err(|_| row_not_found())?;
        match option {
            KindOfOptionType::UNIQUE_FIELDVALUE => {
                let mut unique_values = super::Entities::UniqueFieldValues::GetUniqueFieldValues(
                    &sql_expression,
                    &parsed.form_id,
                    &parsed.field_id,
                    option_name,
                    &parsed.process_value_id,
                    connector
                ).await?;

                has_extensions = unique_values.is_some();
                if has_extensions {
                    if let Some(value) = parsed.value.as_ref() {
                        if let Some(values) = unique_values.as_mut() {
                            let found = values
                                .iter()
                                .enumerate()
                                .find(|e| {
                                    let value_str = match &e.1.1 {
                                        Value::String(s) => s.clone(),
                                        Value::Number(n) => {
                                            if n.is_i64() {
                                                n.as_i64()
                                                    .map(|num| num.to_string())
                                                    .unwrap_or_default()
                                            } else if n.is_u64() {
                                                n.as_u64()
                                                    .map(|num| num.to_string())
                                                    .unwrap_or_default()
                                            } else if n.is_f64() {
                                                n.as_f64()
                                                    .map(|num| num.to_string())
                                                    .unwrap_or_default()
                                            } else {
                                                String::default()
                                            }
                                        }
                                        _ => { String::default() }
                                    };
                                    value.eq(&value_str)
                                });
                            if let Some((index, _)) = found {
                                values.remove(index);
                            }
                        }
                    }
                    field_extensions.unique_field_values = Some(
                        unique_values
                            .iter()
                            .map(|s|
                                s
                                    .iter()
                                    .map(|k| k.1.clone())
                                    .collect::<Value>()
                            )
                            .collect::<_>()
                    );
                }
            }
            _ => {
                // Handle other option types if needed
            }
        }
    }

    if has_extensions {
        repository.molgenDbData.push(field_extensions);
    }

    Ok(())
}
