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
                // writing to database
                ProcessTrackerFuncton::PersistProcessForm => {
                    super::Builder::BuildSavingProcessForm(params)
                }
                ProcessTrackerFuncton::ProcessTemplateLoader => {
                    super::Builder::BuildProcessTemplateLoader(params)
                }
            }
        } else {
            GeneralFunctionFactory::CreateProtocol(function, params)
        }
    }
}
