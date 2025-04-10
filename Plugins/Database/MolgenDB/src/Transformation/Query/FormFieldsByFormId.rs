use crate::{
    DataAccess::{ProcessReader::PatientReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{
        process::DBProcess,
        users::DBUser,
        KindOfFieldType,
        Scheme::{FieldListResultData, FormListResultData, ProcessValueListByPatientIdResultData},
    },
};
use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Entities::{
    Data::FormData::{Field, Form},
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

    let mut processValueId = String::default();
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

    if patientId != "*" {
        let expression =
            GetQueryExpression(&QueryType::QueryProcessValueListByPatientIdResultData.to_string())
                .unwrap();
        let processValues = fetchData::<ProcessValueListByPatientIdResultData>(
            &expression,
            &[&patientId, &userId],
            connector,
        )?;

        let foundProcessValues = processValues
            .iter()
            .enumerate()
            .filter(|s| s.1.patientId.eq(&patientId) && s.1.processId.eq(&processId))
            .collect::<Vec<_>>();

        if !foundProcessValues.is_empty() {
            processValueId = foundProcessValues.first().unwrap().1.id.clone();
        }
    }

    if (patientId == "*") || ((patientId != "*") && !processValueId.is_empty()) {
        let foundProcessOption = processes.iter().enumerate().find(|s| *s.1.id == processId);
        if let Some(foundProcess) = foundProcessOption {
            let formListResult = fetchData::<FormListResultData>(
                &formlistExpression,
                &[&foundProcess.1.id, &userId],
                connector,
            )?;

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
                let fieldListResult = fetchData::<FieldListResultData>(
                    &fieldlistExpression,
                    &[&formId, &userId],
                    connector,
                )?;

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

                    // get options for enumerations
                    if KindOfFieldType::ENUM == fieldEnumType {
                        field.enum_values = super::Entities::EnumOptions::GetEnumOptions(
                            &field.field_id,
                            &formId,
                            &userId,
                            connector,
                        );
                    }

                    // get values from database
                    if (patientId != "*") && !processValueId.is_empty() {
                        match fieldEnumType {
                            KindOfFieldType::ENUM => {
                                field.field_value = super::Entities::EnumValue::GetEnumValue(
                                    &field.field_id,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &userId,
                                    connector,
                                );
                            }
                            KindOfFieldType::STR => {
                                field.field_value = super::Entities::TextValue::GetTextValue(
                                    &field.field_id,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &userId,
                                    connector,
                                );
                            }
                            KindOfFieldType::INTEGER => {
                                field.field_value = super::Entities::NumberValue::GetIntValue(
                                    &field.field_id,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &userId,
                                    connector,
                                );
                            }
                            KindOfFieldType::DATE => {
                                field.field_value = super::Entities::DatetimeValue::GetDateValue(
                                    &field.field_id,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &userId,
                                    connector,
                                );
                            }
                            KindOfFieldType::DATETIME => {
                                field.field_value =
                                    super::Entities::DatetimeValue::GetDatetimeValue(
                                        &field.field_id,
                                        &patientId,
                                        &processValueId,
                                        &formId,
                                        &userId,
                                        connector,
                                    );
                            }
                            KindOfFieldType::BOOL => {
                                field.field_value = super::Entities::BooleanValue::GetBoolValue(
                                    &field.field_id,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &userId,
                                    connector,
                                );
                            }
                            KindOfFieldType::FLOAT => {
                                field.field_value = super::Entities::NumberValue::GetFloatValue(
                                    &field.field_id,
                                    &patientId,
                                    &processValueId,
                                    &formId,
                                    &userId,
                                    connector,
                                );
                            }
                            _ => unreachable!(),
                        }
                    }

                    fields.push(field);
                }

                form.form_fields = Some(fields);
                repository.molgenDbData.push(form);

                return Ok(processes);
            }
        }
    }

    Err(WeldsError::RowNowFound)
}
