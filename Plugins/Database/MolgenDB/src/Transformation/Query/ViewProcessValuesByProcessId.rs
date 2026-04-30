/// Retrieves and processes patient view data for a given process ID, applying filters, user group permissions,
/// and mapping the results into the appropriate view models for further use.
///
/// # Arguments
/// * `INSTANCE` - A static reference to the cache instance for patient rows (enabled with `support_cache` feature).
/// * `expressions` - A slice of strings containing the request parameters (user, pivot columns key, table key, filter URI).
/// * `repository` - Mutable reference to the core data repository where the result will be stored.
/// * `connector` - Reference to the database client for executing queries.
///
/// # Returns
/// * `Ok(())` if the operation is successful and data is pushed to the repository.
/// * `Err(WeldsError)` if any step fails, such as missing parameters, failed queries, or no data found.
///
/// # Workflow
/// 1. Parses request parameters from the input expressions.
/// 2. Builds the request context, including user group IDs and process ID extraction.
/// 3. Loads patient data, using cache if available, otherwise querying the database.
/// 4. Loads patient identifiers in batch for all found patients.
/// 5. Maps the raw patient and identifier data into the `ViewByProcess` model.
/// 6. Pushes the result into the repository.
///
/// # Errors
/// Returns `WeldsError` in cases such as:
/// - Missing or malformed input expressions.
/// - No patients found for the given process/filter.
/// - Database query failures.
/// - Missing required query expressions.
///
/// # Features
/// - Supports optional caching of patient data if the `support_cache` feature is enabled.
/// - Handles user group permissions if enabled in the main configuration.
///
/// # Related Types
/// - `ComplexPatientRow`: Represents a raw patient row from the database.
/// - `ViewByProcess`: Aggregated view model for patients by process.
/// - `CoreDataRepository`: Repository for storing the result.
/// - `Client`: Trait for database connectivity.
///
/// # Example
/// ```ignore
/// let result = GetViewProcessValuesByProcessId(
///     &INSTANCE,
///     &expressions,
///     &mut repository,
///     &connector
/// ).await;
/// ```
use crate::Filtering::CachedFilterManager::raw_cache_factory::SingletonRawReader;
use crate::Transformation::Query::STATIC_COLUMN_LABEL;
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::raw_cache_factory::{
        create_filter_manager,
        get_cached_data,
        get_table_filter_raw_results,
    },
    InternalData::Scheme::{
        PatientIdentifierListResultData,
        ProcessViewModels::{ AggregatedPivotColumns, ComplexPatientRow, FieldValue },
    },
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use Infrastructure::Datasource::QueryType;
use anyhow::anyhow;
use dyn_fmt::AsStrFormatExt;
use function_name::named;
use ordermap::OrderMap;
use std::collections::{ BTreeMap, BTreeSet };
use std::sync::OnceLock;
use welds::{ Client, WeldsError };
use Common::{
    Database::{ FilterTableKey, MsSqlWorker::fetchDataAsync, UriQueryKey },
    Helper::Functions::{ stripslashes, to_static_str },
    Net::getUrlQueryValueByKey,
};
use Entities::{
    Data::{
        FieldCore::Field,
        PatientCore::{ Identifier, PatientCore, Sex },
        ViewByProcessCore::{ ViewByForm, ViewByPatient, ViewByProcess },
    },
    Repositories::CoreDataRepository::CoreDataRepository,
};

type FormKey = String;
type FormPosition = String;
type FormBucket = (FormPosition, Vec<Field>);
type IdentifierMap = BTreeMap<String, Vec<Identifier>>;

#[derive(Debug)]
struct RequestParams {
    user: String,
    sql_pivot_columns_expression: String,
    sql_table_expression: String,
    filter_uri: String,
}

#[derive(Debug)]
struct RequestContext {
    user: String,
    filter_uri: String,
    process_id: String,
    user_group_ids: String,
    sql_pivot_columns_expression: String,
    sql_table_expression: String,
}

#[named]
pub(crate) async fn GetViewProcessValuesByProcessId(
    #[cfg(
        feature = "support_cache"
    )] INSTANCE: &'static OnceLock<SingletonRawReader<ComplexPatientRow>>,
    expressions: &[String],
    repository: &mut CoreDataRepository,
    connector: &dyn Client
) -> anyhow::Result<(), WeldsError> {
    #[cfg(feature = "no_cache_support")]
    static INSTANCE: OnceLock<SingletonRawReader<ComplexPatientRow>> = OnceLock::new();

    let params = parse_request_params(expressions)?;
    let ctx = build_request_context(params, connector).await?;

    let patients = load_patients(&INSTANCE, &ctx, function_name!(), connector).await?;
    if patients.is_empty() {
        return Err(WeldsError::RowNowFound);
    }

    let identifier_map = load_identifiers_batch(&patients, connector).await?;
    let view_by_process = map_view_by_process(&patients, &identifier_map);

    if view_by_process.patientsByProcess.is_empty() {
        return Err(WeldsError::RowNowFound);
    }

    repository.molgenDbData.push(Box::new(view_by_process));
    Ok(())
}

fn parse_request_params(expressions: &[String]) -> anyhow::Result<RequestParams, WeldsError> {
    let raw = expressions
        .first()
        .ok_or_else(|| WeldsError::Other(anyhow!("Missing expressions input.")))?;

    let options: Vec<&str> = raw.split(';').collect();

    let user = options
        .first()
        .ok_or_else(|| WeldsError::Other(anyhow!("Missing user in expressions.")))?
        .to_string();

    let sql_pivot_columns_expression = GetQueryExpression(
        options.get(1).ok_or_else(|| WeldsError::Other(anyhow!("Missing pivot-column query key.")))?
    )
        .ok_or_else(|| WeldsError::Other(anyhow!("Pivot-column query expression not found.")))?
        .to_string();

    let sql_table_expression = GetQueryExpression(
        options.get(2).ok_or_else(|| WeldsError::Other(anyhow!("Missing table query key.")))?
    )
        .ok_or_else(|| WeldsError::Other(anyhow!("Table query expression not found.")))?
        .to_string();

    let filter_uri = options
        .get(3)
        .map(|v| to_static_str((*v).to_string()).to_string())
        .unwrap_or_default();

    Ok(RequestParams {
        user,
        sql_pivot_columns_expression,
        sql_table_expression,
        filter_uri,
    })
}

async fn build_request_context(
    params: RequestParams,
    connector: &dyn Client
) -> anyhow::Result<RequestContext, WeldsError> {
    let usergroup_support =
        Infrastructure::MainSetup::MainConfigFactory::getConfig().usergroupsupport;

    if usergroup_support {
        let _ = Infrastructure::MainSetup::reorganizeUserGroups(false);
    }

    let user_group_ids = CreateUserGroupIds(usergroup_support, &params.user, connector).await?;
    let process_id = extract_process_id(&params.filter_uri)?;

    Ok(RequestContext {
        user: params.user,
        filter_uri: params.filter_uri,
        process_id,
        user_group_ids,
        sql_pivot_columns_expression: params.sql_pivot_columns_expression,
        sql_table_expression: params.sql_table_expression,
    })
}

fn extract_process_id(filter_uri: &str) -> anyhow::Result<String, WeldsError> {
    getUrlQueryValueByKey(filter_uri, &UriQueryKey::PId.to_string()).ok_or_else(||
        WeldsError::Other(anyhow!("No correct process id found in the query."))
    )
}

async fn load_patients(
    instance: &'static OnceLock<SingletonRawReader<ComplexPatientRow>>,
    ctx: &RequestContext,
    function_name: &str,
    connector: &dyn Client
) -> anyhow::Result<Vec<ComplexPatientRow>, WeldsError> {
    if let Some(cached) = get_cached_data(instance, &ctx.user, function_name, &ctx.filter_uri) {
        return Ok(cached);
    }

    let run_filters = if ctx.filter_uri.is_empty() {
        false
    } else {
        create_filter_manager(instance, &ctx.filter_uri)
    };

    let pivot_columns = load_pivot_columns(
        &ctx.sql_pivot_columns_expression,
        &ctx.process_id,
        connector
    ).await?;

    let sql_query = ctx.sql_table_expression.format(
        &[&format!("'{}'", ctx.process_id), &ctx.user_group_ids, &pivot_columns]
    );

    get_table_filter_raw_results::<ComplexPatientRow>(
        instance,
        #[cfg(feature = "support_cache")] &ctx.user,
        #[cfg(feature = "support_cache")] function_name,
        &mut sql_query.to_string(),
        run_filters,
        &ctx.filter_uri,
        connector
    ).await
}

async fn load_pivot_columns(
    sql_expression: &str,
    process_id: &str,
    connector: &dyn Client
) -> anyhow::Result<String, WeldsError> {
    let rows = fetchDataAsync::<AggregatedPivotColumns>(
        sql_expression,
        &[&process_id.to_string()],
        connector
    ).await?;

    rows.first()
        .map(|row| row.pivotColumns.clone())
        .ok_or_else(|| {
            WeldsError::Other(anyhow!("No correct pivot columns found for the process view."))
        })
}

async fn load_identifiers_batch(
    patients: &[ComplexPatientRow],
    connector: &dyn Client
) -> anyhow::Result<IdentifierMap, WeldsError> {
    let patient_ids: BTreeSet<String> = patients
        .iter()
        .map(|p| p.patient_id.to_string())
        .collect();

    if patient_ids.is_empty() {
        return Ok(BTreeMap::new());
    }

    let sql_identifier_query = GetQueryExpression(
        &QueryType::QueryPatientIdentifierListResultData.to_string()
    ).ok_or_else(|| {
        WeldsError::Other(
            anyhow!("Query expression for batch patient identifier loading not found.")
        )
    })?;

    let joined_ids = patient_ids
        .iter()
        .map(|x| format!("'{}'", x.to_string()))
        .collect::<Vec<_>>()
        .join(",");

    let query = sql_identifier_query.format(&[&joined_ids]);
    let rows = fetchDataAsync::<PatientIdentifierListResultData>(
        &query,
        &[&joined_ids],
        connector
    ).await?;

    let mut map: IdentifierMap = BTreeMap::new();

    for row in rows {
        let patient_id = row.id.as_ref().map(ToString::to_string).unwrap_or_default();

        let identifier_type = match row.identifier_type.as_ref() {
            Some(v) => v,
            None => {
                continue;
            }
        };

        let identifier_value = match row.identifier_value.as_ref() {
            Some(v) => v,
            None => {
                continue;
            }
        };

        map.entry(patient_id)
            .or_default()
            .push(Identifier {
                identifierType: identifier_type.clone(),
                value: Some(identifier_value.clone()),
            });
    }

    Ok(map)
}

fn map_view_by_process(
    patients: &[ComplexPatientRow],
    identifier_map: &IdentifierMap
) -> ViewByProcess {
    let patients_by_process = patients
        .iter()
        .map(|patient| map_view_by_patient(patient, identifier_map))
        .collect();

    ViewByProcess {
        patientsByProcess: patients_by_process,
        ..Default::default()
    }
}

fn map_view_by_patient(
    patient: &ComplexPatientRow,
    identifier_map: &IdentifierMap
) -> ViewByPatient {
    let patient_id = patient.patient_id.to_string();

    let mut patient_core = map_patient_core(patient);
    if let Some(identifiers) = identifier_map.get(&patient_id) {
        if !identifiers.is_empty() {
            patient_core.identifiers = Some(identifiers.clone());
        }
    }

    ViewByPatient {
        patient: patient_core,
        fieldsByForms: map_forms(patient),
        ..Default::default()
    }
}

fn map_patient_core(patient: &ComplexPatientRow) -> PatientCore {
    PatientCore {
        id: Some(patient.patient_id.to_string()),
        first_name: patient.first_name.clone(),
        last_name: patient.last_name.clone(),
        primary_hospital_id: patient.primary_hospital_id.clone(),
        date_of_birth: serde_json::Value::from(patient.date_of_birth.clone()),
        sex: map_sex(&patient.sex),
        ..Default::default()
    }
}

fn map_sex(value: &str) -> Sex {
    match value {
        "f" => Sex::Female,
        "m" => Sex::Male,
        _ => Sex::Unknown,
    }
}

fn map_forms(patient: &ComplexPatientRow) -> Vec<ViewByForm> {
    let mut grouped: OrderMap<FormKey, FormBucket> = OrderMap::new();

    for (column_name, raw_value) in &patient.fields {
        if column_name == STATIC_COLUMN_LABEL {
            continue;
        }

        let Some(field_value) = parse_field_value(raw_value) else {
            continue;
        };

        let Some(form_id) = field_value.formId.as_ref().map(|v| v.to_lowercase()) else {
            continue;
        };

        let Some(form_pos) = field_value.formPos.clone() else {
            continue;
        };

        grouped
            .entry(form_id)
            .or_insert_with(|| (form_pos.to_string(), Vec::new()))
            .1.push(map_field(&field_value));
    }

    let mut forms: Vec<(String, FormBucket)> = grouped.into_iter().collect();
    forms.sort_by_key(|(_, (form_pos, _))| form_pos.clone());

    forms
        .into_iter()
        .map(|(form_id, (_, mut fields))| {
            fields.sort_by_key(|f| f.field_order);
            ViewByForm { form_id, fields }
        })
        .collect()
}

fn parse_field_value(raw_value: &serde_json::Value) -> Option<FieldValue> {
    let normalized = stripslashes(&raw_value.to_string().trim_matches(&['"'])).unwrap_or_default();

    serde_json::from_str::<FieldValue>(&normalized).ok()
}

fn map_field(field_value: &FieldValue) -> Field {
    let field_type = field_value.fieldType.clone().unwrap_or_default();

    Field {
        field_id: field_value.fieldId.as_ref().map(|v| v.to_lowercase()),
        field_name: field_value.fieldName.as_ref().unwrap_or(&String::default()).clone(),
        field_abbreviation: field_value.fieldAbbreviation.clone(),
        field_label: field_value.fieldLabel.clone(),
        field_type: field_type.clone(),
        field_mandatory: field_value.fieldMandatory,
        field_value: map_field_json_value(field_value, &field_type),
        field_order: field_value.fieldPos,
        active: field_value.fieldActive,
        field_child_form_id: None,
        field_child_forms: None,
        field_options: None,
        enum_options: None,
    }
}

fn map_field_json_value(field_value: &FieldValue, field_type: &str) -> serde_json::Value {
    match field_type.to_uppercase().parse::<FilterTableKey>() {
        Ok(FilterTableKey::STR) =>
            field_value.textvalue
                .as_ref()
                .map(|v| serde_json::Value::String(v.clone()))
                .unwrap_or(serde_json::Value::Null),

        Ok(FilterTableKey::BOOL) =>
            field_value.boolvalue.map(serde_json::Value::Bool).unwrap_or(serde_json::Value::Null),

        Ok(FilterTableKey::DATE) =>
            field_value.datevalue
                .as_deref()
                .map(parse_date_to_json)
                .unwrap_or(serde_json::Value::Null),

        Ok(FilterTableKey::FLOAT) | Ok(FilterTableKey::INTEGER) =>
            field_value.numbervalue
                .as_ref()
                .map(|v| serde_json::Value::from(v.clone()))
                .unwrap_or(serde_json::Value::Null),

        Ok(FilterTableKey::ENUM) =>
            field_value.enumvalue
                .as_ref()
                .map(|v| serde_json::Value::from(v.clone()))
                .unwrap_or(serde_json::Value::Null),

        _ => serde_json::Value::Null,
    }
}

fn parse_date_to_json(value: &str) -> serde_json::Value {
    if let Ok(date_time) = chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S") {
        return serde_json::Value::from(date_time.date().to_string());
    }

    if let Ok(date) = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return serde_json::Value::from(date.to_string());
    }

    serde_json::Value::Null
}
