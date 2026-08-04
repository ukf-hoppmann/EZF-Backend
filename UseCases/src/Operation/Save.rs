/// Represents a save operation that applies changes to a data source.
///
/// `Save` is a struct that encapsulates the logic for persisting data through a configured
/// data source. It implements the `IOperation` trait to provide a standard interface for
/// executing save operations.
///
/// # Fields
///
/// * `dataSource` - An optional boxed trait object implementing `IDataSource` that handles
///   the actual data persistence.
/// * `loadOptions` - Optional configuration settings extracted from the data source's request.
///
/// # Examples
///
/// ```ignore
/// let data_source = Box::new(MyDataSource::new());
/// let mut save_op = Save::new(data_source);
/// let result = save_op.apply("user123")?;
/// ```
///
/// # Implementation Details
///
/// - The struct is cloneable via manual implementation to support cloning trait objects.
/// - Upon instantiation via `new()`, it automatically extracts optional configuration
///   from the data source's request through `operationSetup()`.
/// - The `apply()` method delegates the save operation to the underlying data source.
use crate::Interfaces::{ IDataSource::IDataSource, IOperation::IOperation, IResponse::IResponse };
use std::io::{ Error, ErrorKind };

#[derive(Default)]
pub struct Save {
    pub(crate) dataSource: Option<Box<dyn IDataSource>>,
    pub(crate) loadOptions: Option<super::Optionals>,
}

impl Clone for Save {
    fn clone(&self) -> Self {
        Self {
            loadOptions: self.loadOptions.clone(),
            dataSource: self.dataSource.as_ref().map(|source| source.to_src_box()),
        }
    }
}

impl IOperation for Save {
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        match self.dataSource.as_mut() {
            Some(source) => source.apply(user),
            None => Err(Error::from(ErrorKind::Other).into()),
        }
    }

    fn getDatasource(&self) -> Option<Box<dyn IDataSource>> {
        if let Some(source) = self.dataSource.as_ref() {
            return Some(source.to_src_box());
        }

        None
    }

    fn to_op_box(&self) -> Box<dyn IOperation> {
        let this = self.clone();
        Box::new(this)
    }
}

impl Save {
    pub fn new(dataSource: Box<dyn IDataSource>) -> Self {
        let mut this = Self::default();
        this.dataSource = Some(dataSource);
        this.operationSetup();
        this
    }

    fn operationSetup(&mut self) {
        self.loadOptions = self.dataSource
            .as_ref()
            .and_then(|source| source.getRequest().getOptionals());
    }
}
