use UseCases::Interfaces::IResponse::IResponse;

#[derive(Default)]
pub(crate) struct DatabaseResponse {}

impl IResponse for DatabaseResponse {
    fn to_string(&self) -> String {
        format!("{} - {}", "Georg", "30.11.66")
    }
}
