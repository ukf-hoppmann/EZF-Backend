/// Represents the result data of an operation.
///
/// # Fields
///
/// * `id` - A unique identifier for the result data. This field is skipped during serialization.
/// * `result` - A string containing the result of the operation.
///
/// # Derives
///
/// * `Debug` - Enables debug formatting.
/// * `Default` - Enables default value creation.
/// * `Clone` - Enables cloning.
/// * `Hash` - Enables hashing.
/// * `Eq` - Enables equality comparison.
/// * `PartialEq` - Enables partial equality comparison.
/// * `Serialize` - Enables serialization.
/// * `Deserialize` - Enables deserialization.
///
/// # Implementations
///
/// * [`IDynamic`] - Enables dynamic dispatch via [`Any`].
/// * [`IData`] - Provides data type information and serialization methods.
///
/// # Examples
///
/// ```rust
/// use Entities::Data::Result::ResultData;
/// let result_data = ResultData::new("some result");
/// assert_eq!(result_data.result, "some result");
/// ```
use serde::{ Deserialize, Serialize };
use uuid::Uuid;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct ResultData {
    #[serde(skip)]
    pub id: Uuid,
    pub result: String,
}

impl ResultData {
    #[must_use]
    pub fn new(result: &str) -> Self {
        Self {
            id: Uuid::default(),
            result: result.to_owned(),
        }
    }
}
