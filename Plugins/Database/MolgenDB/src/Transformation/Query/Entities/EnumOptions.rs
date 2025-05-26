/// This module imports necessary components for handling enum options in queries.
///
/// - `GetQueryExpression` is imported from the `DataAccess::SqlScripts` module and is likely used to construct or retrieve SQL query expressions.
/// - `EnumOptionsResultData` is imported from the `InternalData::Scheme` module and represents the result data structure for enum options.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::EnumOptionsResultData,
};
use welds::connections::mssql::MssqlClient;
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Infrastructure::Datasource::QueryType;

pub(crate) fn GetEnumOptions(
    fieldId: &String,
    formId: &String,
    userId: &String,
    connector: &mut MssqlClient,
) -> Option<Vec<String>> {
    let expression =
        GetQueryExpression(&QueryType::QueryEnumOptionsResultData.to_string()).unwrap();
    let enumOptionsResult =
        fetchData::<EnumOptionsResultData>(&expression, &[fieldId, formId, userId], connector);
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
