use crate::{
    Data::Error::ErrorData,
    Interfaces::{IData::IData, IDataRepository::IDataRepository, KindOfRepoType},
};
use serde::{Deserialize, Serialize};
use serde_json::error;

#[repr(C)]
#[derive(Default, Serialize, Deserialize)]
pub struct ErrorRepository {
    pub error: Option<Box<dyn IData>>,
}

#[typetag::serde]
impl IDataRepository for ErrorRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::ERRORREPO
    }

    fn to_json(&self, inner: bool) -> error::Result<String> {
        if inner {
            serde_json::to_string(&self.error)
        } else {
            serde_json::to_string(self)
        }
    }
}

impl ErrorRepository {
    #[must_use]
    pub fn new(msg: &str, detail: Option<&String>) -> Self {
        let message = format!(
            "{} on {}.",
            msg,
            chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S UTC")
        );

        Self {
            error: Some(Box::new(ErrorData::new(&message, detail))),
        }
    }
}
