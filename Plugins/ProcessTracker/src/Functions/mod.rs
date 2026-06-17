/// The `FunctionFactory` module provides a factory function for creating `Protocol` objects
/// based on a given function name and parameters. It matches the provided function name
/// (as a string) to a corresponding `ProcessTrackerFuncton` enum variant, and delegates
/// the construction of the `Protocol` to the appropriate builder function in the `Builder` module.
/// If the function name does not match any known `ProcessTrackerFuncton`, it falls back to
/// the `GeneralFunctionFactory::CreateProtocol` implementation.
///
/// # Functions
///
/// - `CreateProtocol(function: &str, params: &str) -> Protocol`
///
///   Attempts to parse the `function` string into a `ProcessTrackerFuncton` enum variant.
///   If successful, calls the corresponding builder function with the provided `params`.
///   If parsing fails, delegates protocol creation to the general function factory.
///
/// # Usage
///
/// This module is intended for internal use within the crate and is not exposed publicly.
/// It is used to centralize the logic for creating protocol objects based on function names,
/// supporting both read and write operations to the database.
pub(crate) mod Builder;

pub(crate) mod FunctionFactory {
    use UseCases::{
        GeneralFunctionFactory,
        Protocol::{ Builder::Protocol, ProcessTrackerFuncton },
    };

    pub(crate) fn CreateProtocol(function: &str, params: &str) -> Protocol {
        let functionEnumResult = function.parse::<ProcessTrackerFuncton>();
        if let Ok(functionEnum) = functionEnumResult {
            match functionEnum {
                // reading from database
                ProcessTrackerFuncton::GetTemplateProcessList => {
                    super::Builder::BuildTemplateProcessList(params)
                }
                ProcessTrackerFuncton::GetFormListByProcessId => {
                    super::Builder::BuildFormListByProcessId(params)
                }
                ProcessTrackerFuncton::GetFormFieldsByFormId => {
                    super::Builder::BuildFormFieldsByFormId(params)
                }
                ProcessTrackerFuncton::GetRecursiveFormFieldsByFormId => {
                    super::Builder::BuildRecursiveFormFieldsByFormId(params)
                }
                ProcessTrackerFuncton::GetFieldExtension => {
                    super::Builder::BuildFieldExtension(params)
                }
                ProcessTrackerFuncton::GetProcessListByPatientId => {
                    super::Builder::BuildProcessListByPatientId(params)
                }
                ProcessTrackerFuncton::GetViewByProcessIdRowCount => {
                    super::Builder::BuildViewByProcessIdRowCount(params)
                }
                ProcessTrackerFuncton::GetViewByProcessId => {
                    super::Builder::BuildViewByProcessId(params)
                }
                // writing to database
                ProcessTrackerFuncton::PersistProcessForm => {
                    super::Builder::BuildPersistProcessForm(params)
                }
                ProcessTrackerFuncton::PersistRecursiveProcessForm => {
                    super::Builder::BuildPersistRecursiveProcessForm(params)
                }
                ProcessTrackerFuncton::ProcessTemplateImporter => {
                    super::Builder::BuildProcessTemplateImporter(params)
                }
                ProcessTrackerFuncton::DatasetImporter => {
                    super::Builder::BuildDatasetImporter(params)
                }
                ProcessTrackerFuncton::DatasetExporter => {
                    super::Builder::BuildDatasetExporter(params)
                }
                UseCases::Protocol::ProcessTrackerFuncton::PersistAllPatientsForAnalysis => {
                    super::Builder::BuildPersistAllPatientsForAnalysis(params)
                }
            }
        } else {
            GeneralFunctionFactory::CreateProtocol(function, params)
        }
    }
}
