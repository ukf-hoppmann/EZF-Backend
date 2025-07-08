/// This module imports necessary components for handling enum options in queries.
///
/// - `GetQueryExpression` is imported from the `DataAccess::SqlScripts` module and is likely used to construct or retrieve SQL query expressions.
/// - `EnumOptionsResultData` is imported from the `InternalData::Scheme` module and represents the result data structure for enum options.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::EnumOptionsResultData,
};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetEnumOptions(
    fieldId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Option<Vec<String>>, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryEnumOptionsResultData.to_string()).unwrap();
    let valueVec =
        fetchDataAsync::<EnumOptionsResultData>(&expression, &[fieldId, formId], connector).await?;
    if !valueVec.is_empty() {
        return Ok(Some(
            valueVec
                .iter()
                .enumerate()
                .map(|s| s.1.enum_option.clone())
                .collect::<Vec<String>>(),
        ));
    }

    Ok(None)
}
