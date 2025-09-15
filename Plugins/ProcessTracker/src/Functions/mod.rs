/// The `FunctionFactory` module provides a factory function for creating `Protocol` objects
/// based on the provided function name and parameters. It matches the function name to a
/// corresponding `ProcessTrackerFuncton` variant and delegates the construction of the
/// protocol to the appropriate builder function. If the function name does not match any
/// known `ProcessTrackerFuncton`, it falls back to the general function factory.
///
/// # Functions
///
/// - `CreateProtocol(function: &str, params: &str) -> Protocol`
///
///   Attempts to parse the `function` string into a `ProcessTrackerFuncton` enum variant.
///   If successful, it calls the corresponding builder function with the provided `params`.
///   If parsing fails, it delegates protocol creation to the `GeneralFunctionFactory`.
///
/// # Usage
///
/// This module is intended for internal use within the crate and is not exposed publicly.
pub(crate) mod Builder;

pub(crate) mod FunctionFactory {
    use UseCases::{
        GeneralFunctionFactory,
        Protocol::{Builder::Protocol, ProcessTrackerFuncton},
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
                    super::Builder::BuildSavingProcessForm(params)
                }
                ProcessTrackerFuncton::ProcessTemplateLoader => {
                    super::Builder::BuildProcessTemplateLoader(params)
                }
                ProcessTrackerFuncton::DatasetLoader => super::Builder::BuildDatasetLoader(params),
            }
        } else {
            GeneralFunctionFactory::CreateProtocol(function, params)
        }
    }
}
