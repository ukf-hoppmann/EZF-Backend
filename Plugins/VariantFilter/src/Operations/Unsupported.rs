/// Represents an unsupported operation in the VariantFilter plugin.
///
/// This struct is used to handle requests for VariantFilter functions that are not supported
/// or recognized. When applied, it returns an error indicating which function is unsupported.
///
/// # Fields
///
/// * `function` - The name of the unsupported VariantFilter function that was requested.
///
/// # Example
///
/// ```ignore
/// let op = UnsupportedOperation::new(&protocol);
/// let result = op.apply("user123");
/// // Returns: Err(anyhow::Error) with message "unsupported VariantFilter function {function_name}"
/// ```
use UseCases::{
    Interfaces::{ IDataSource::IDataSource, IOperation::IOperation, IResponse::IResponse },
    Protocol::Builder::Protocol,
};

#[derive(Debug, Clone)]
pub(crate) struct UnsupportedOperation {
    function: String,
}

impl UnsupportedOperation {
    pub(crate) fn new(protocol: &Protocol) -> Self {
        Self {
            function: protocol.params.clone(),
        }
    }
}

impl IOperation for UnsupportedOperation {
    fn apply(&mut self, _user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Err(anyhow::anyhow!("unsupported VariantFilter function {}", self.function))
    }

    fn getDatasource(&self) -> Option<Box<dyn IDataSource>> {
        None
    }

    fn to_op_box(&self) -> Box<dyn IOperation> {
        Box::new(self.clone())
    }
}
