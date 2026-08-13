use Entities::{
    Data::FieldExtensions::FieldExtensions,
    Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;
use welds::{ Client, WeldsError };
use crate::{
    DataAccess::SqlAssets::get_query_expression,
    InternalData::KindOfOptionType,
    Transformation::{ Query::row_not_found, Write::Entities::reduced_owner_unique_values },
};

struct ParsedExpression {
    expression: String,
    form_id: String,
    field_id: String,
    option_names: Vec<String>,
    form_value_id: Option<String>,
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

    let [form_id, field_id, option_names_part, form_value_id_part]: [&str; 4] = params
        .try_into()
        .map_err(|_| row_not_found())?;

    let option_names: Vec<String> = option_names_part
        .split(',')
        .map(str::trim)
        .into_iter()
        .map(|e| { e.to_lowercase() })
        .collect();

    let form_value_id = if form_value_id_part.ne("*") {
        Some(form_value_id_part.to_string())
    } else {
        None
    };

    Ok(ParsedExpression {
        expression: expression.to_string(),
        form_id: form_id.to_string(),
        field_id: field_id.to_string(),
        option_names,
        form_value_id,
    })
}

pub(crate) async fn create_field_extensions(
    expressions: &[String],
    repository: &mut Box<CoreDataRepository>,
    connector: &dyn Client
) -> anyhow::Result<(), WeldsError> {
    let parsed = parse_expression(expressions)?;
    let sql_expression = resolve_to_script(&parsed.expression)?;

    let mut has_extensions = false;
    let mut field_extensions = Box::new(FieldExtensions::default());

    for option_name in parsed.option_names.iter() {
        let option_type = option_name
            .to_uppercase()
            .parse::<KindOfOptionType>()
            .unwrap_or(KindOfOptionType::Unknown);

        match option_type {
            KindOfOptionType::UNIQUE_FIELDVALUE => {
                let unique_values = super::Entities::UniqueFieldValues::GetUniqueFieldValues(
                    &sql_expression,
                    &parsed.form_id,
                    &parsed.field_id,
                    option_name,
                    connector
                ).await?;

                let form_value_id = parsed.form_value_id
                    .as_ref()
                    .map(|s| s.as_str())
                    .unwrap_or_default();

                let reduced_unique_value = reduced_owner_unique_values(
                    form_value_id,
                    unique_values
                );

                has_extensions = !reduced_unique_value.is_empty();
                if has_extensions {
                    let v = reduced_unique_value
                        .iter()
                        .map(|s| s.1.clone())
                        .collect::<Vec<_>>();
                    field_extensions.unique_field_values = Some(v);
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
