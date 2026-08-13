/// A struct representing a load operation that retrieves data from a data source.
///
/// `Load` encapsulates the logic for loading data through a configured data source
/// and manages optional load parameters.
///
/// # Fields
///
/// * `dataSource` - An optional boxed trait object implementing `IDataSource` that
///   handles the actual data retrieval. This is the primary component for performing
///   load operations.
/// * `loadOptions` - An optional set of load configuration options extracted from
///   the data source's request parameters.
///
/// # Example
///
/// ```ignore
/// let data_source = Box::new(/* some IDataSource implementation */);
/// let load_op = Load::new(data_source);
/// let result = load_op.apply("user_id")?;
/// ```
///
/// # Implementation Notes
///
/// - `Load` implements `Clone` to support deep copying, including cloning of the
///   underlying data source trait object.
/// - It implements `IOperation` to define standard operation behaviors like `apply`,
///   `getDatasource`, and `to_op_box`.
/// - Upon instantiation via `new()`, the struct automatically initializes load options
///   from the data source's request configuration.
use crate::Interfaces::{ IDataSource::IDataSource, IOperation::IOperation, IResponse::IResponse };
use std::io::{ Error, ErrorKind };

#[derive(Default)]
pub struct Load {
    pub(crate) dataSource: Option<Box<dyn IDataSource>>,
    pub(crate) loadOptions: Option<super::Optionals>,
}

impl Clone for Load {
    fn clone(&self) -> Self {
        Self {
            loadOptions: self.loadOptions.clone(),
            dataSource: self.dataSource.as_ref().map(|source| source.to_src_box()),
        }
    }
}

impl IOperation for Load {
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

impl Load {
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
