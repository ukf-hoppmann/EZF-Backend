/// This module imports necessary components for handling enum options in queries.
///
/// - `GetQueryExpression` is imported from the `DataAccess::SqlScripts` module and is likely used to construct or retrieve SQL query expressions.
/// - `EnumOptionsResultData` is imported from the `InternalData::Scheme` module and represents the result data structure for enum options.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::EnumOptionsResultData,
};
use welds::Client;
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetEnumOptions(
    fieldId: &String,
    formId: &String,
    connector: &dyn Client,
) -> Option<Vec<String>> {
    let expression =
        GetQueryExpression(&QueryType::QueryEnumOptionsResultData.to_string()).unwrap();
    let enumOptionsResult =
        fetchDataAsync::<EnumOptionsResultData>(&expression, &[fieldId, formId], connector).await;
    if let Ok(valueVec) = enumOptionsResult.as_ref() {
        return Some(
            valueVec
                .iter()
                .enumerate()
                .map(|s| s.1.enum_option.clone())
                .collect::<Vec<String>>(),
        );
    }

    None
}
