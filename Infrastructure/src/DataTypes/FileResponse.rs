use UseCases::Interfaces::IResponse::IResponse;

#[derive(Default)]
pub(crate) struct FileResponse {}

impl IResponse for FileResponse {
    fn to_string(&self) -> String {
        format!("{} - {}", "Georg", "30.11.66")
    }
}
