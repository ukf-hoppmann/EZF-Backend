use rocket_okapi::okapi::{
    openapi3::{ OpenApi, Operation, Parameter, ParameterValue, RefOr },
    schemars::schema::{ InstanceType, SchemaObject, SingleOrVec },
};

pub(crate) const MULTILINE_FORMAT: &str = "multiline";

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriQueryKey {
        PId = 0x1,
        FId = 0x2,
        Table = 0x3,
        Filter = 0x4,
        Template = 0x5,
        PFvId = 0x6,
        CFvId = 0x7,
        IncludeInactives = 0x10,
    }
}

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriExtensionQueryKey {
        FormId = 0x1,
        FieldId = 0x2,
        OptionNames = 0x3,
        Value = 0x4,
        FormValueId = 0x5,
    }
}

fn mark_operation_parameters(
    operation: Option<&mut Operation>,
    parameter_name: &str,
    method: &str,
    path: &str
) -> Result<usize, String> {
    let Some(operation) = operation else {
        return Ok(0);
    };

    mark_parameter_list(&mut operation.parameters, parameter_name, &format!("{method} {path}"))
}

fn mark_parameter_list(
    parameters: &mut [RefOr<Parameter>],
    parameter_name: &str,
    owner: &str
) -> Result<usize, String> {
    let mut marked_parameters = 0usize;

    for (index, parameter_or_reference) in parameters.iter_mut().enumerate() {
        let RefOr::Object(parameter) = parameter_or_reference else {
            continue;
        };

        let context = format!("{owner}, parameter #{index}");

        if mark_parameter_as_multiline(parameter, parameter_name, &context)? {
            marked_parameters += 1;
        }
    }

    Ok(marked_parameters)
}

fn mark_parameter_as_multiline(
    parameter: &mut Parameter,
    parameter_name: &str,
    context: &str
) -> Result<bool, String> {
    if parameter.name != parameter_name {
        return Ok(false);
    }

    if !parameter.location.eq_ignore_ascii_case("query") {
        return Ok(false);
    }

    match &mut parameter.value {
        ParameterValue::Schema { schema, .. } => {
            mark_schema_as_multiline(
                schema,
                &format!("{context}, query parameter '{}'", parameter.name)
            )?;
        }

        ParameterValue::Content { content } => {
            let mut schema_count = 0usize;

            for (content_type, media_type) in content.iter_mut() {
                let Some(schema) = media_type.schema.as_mut() else {
                    continue;
                };

                mark_schema_as_multiline(
                    schema,
                    &format!(
                        "{context}, query parameter '{}', content type '{}'",
                        parameter.name,
                        content_type
                    )
                )?;

                schema_count += 1;
            }

            if schema_count == 0 {
                return Err(
                    format!(
                        "{context}: query parameter '{}' uses content \
                     without a schema",
                        parameter.name
                    )
                );
            }
        }
    }

    Ok(true)
}

fn mark_schema_as_multiline(schema: &mut SchemaObject, context: &str) -> Result<(), String> {
    if let Some(reference) = schema.reference.as_deref() {
        return Err(
            format!(
                "{context}: the parameter schema references '{reference}'. \
             Modify the referenced component schema instead of adding \
             format='multiline' next to the reference"
            )
        );
    }

    match schema.instance_type.as_ref() {
        Some(instance_types) if !instance_types.contains(&InstanceType::String) => {
            return Err(
                format!(
                    "{context}: only string query parameters can be marked \
                 as multiline"
                )
            );
        }

        Some(_) => {}

        None => {
            schema.instance_type = Some(SingleOrVec::Single(Box::new(InstanceType::String)));
        }
    }

    schema.format = Some(MULTILINE_FORMAT.to_owned());

    Ok(())
}

pub(crate) fn mark_query_parameters_as_multiline(
    spec: &mut OpenApi,
    parameter_name: &str
) -> Result<usize, String> {
    let parameter_name = parameter_name.trim();

    if parameter_name.is_empty() {
        return Err("The multiline query parameter name must not be empty".to_owned());
    }

    let mut marked_parameters = 0usize;

    if let Some(components) = spec.components.as_mut() {
        for (component_name, parameter_or_reference) in components.parameters.iter_mut() {
            let RefOr::Object(parameter) = parameter_or_reference else {
                continue;
            };

            let context = format!("#/components/parameters/{component_name}");

            if mark_parameter_as_multiline(parameter, parameter_name, &context)? {
                marked_parameters += 1;
            }
        }
    }

    for (path, path_item) in spec.paths.iter_mut() {
        marked_parameters += mark_parameter_list(
            &mut path_item.parameters,
            parameter_name,
            &format!("PATH {path}")
        )?;

        marked_parameters += mark_operation_parameters(
            path_item.get.as_mut(),
            parameter_name,
            "GET",
            path
        )?;

        marked_parameters += mark_operation_parameters(
            path_item.put.as_mut(),
            parameter_name,
            "PUT",
            path
        )?;

        marked_parameters += mark_operation_parameters(
            path_item.post.as_mut(),
            parameter_name,
            "POST",
            path
        )?;

        marked_parameters += mark_operation_parameters(
            path_item.delete.as_mut(),
            parameter_name,
            "DELETE",
            path
        )?;

        marked_parameters += mark_operation_parameters(
            path_item.options.as_mut(),
            parameter_name,
            "OPTIONS",
            path
        )?;

        marked_parameters += mark_operation_parameters(
            path_item.head.as_mut(),
            parameter_name,
            "HEAD",
            path
        )?;

        marked_parameters += mark_operation_parameters(
            path_item.patch.as_mut(),
            parameter_name,
            "PATCH",
            path
        )?;

        marked_parameters += mark_operation_parameters(
            path_item.trace.as_mut(),
            parameter_name,
            "TRACE",
            path
        )?;
    }

    Ok(marked_parameters)
}
