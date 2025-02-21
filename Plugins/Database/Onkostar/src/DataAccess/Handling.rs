use std::path::Path;

use chrono::NaiveDateTime;
use log::LevelFilter;
use serde::{Deserialize, Serialize};
use Common::{Helper::Functions::writefilefromstring, Logging::Logger::Log};

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct TimestampResult {
    pub timestamp: Option<String>,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct PatientIdentifier {
    #[serde(skip)]
    pub precalulatedTimestamp: NaiveDateTime,
    pub timestamp: String,
    pub timestampfile: String,
    pub pizlist: Vec<String>,
}

fn _WriteTimestampFile(customContent: &String) -> bool {
    let parts: Vec<&str> = customContent.split('|').collect();
    let mut result = 2 == parts.len();

    let timestampfile = parts.first();
    result = result && timestampfile.is_some();
    let timestampdata = parts.last();
    result = result && timestampdata.is_some();

    if result {
        let timestampResult = TimestampResult {
            timestamp: Some(timestampdata.unwrap().to_string()),
        };
        let serializedResult = serde_json::to_string(&timestampResult);

        if let Ok(ref timestamp) = serializedResult {
            let filename = timestampfile.unwrap();
            if !filename.is_empty() {
                let writeResult = writefilefromstring(filename, timestamp);
                if writeResult.is_ok() {
                    let path = Path::new(filename);
                    let file = path.file_name().unwrap().to_str().unwrap();

                    Log::Dump(
                        "Timestamp file '{}' has been written successfully.",
                        Common::Logging::LogConstants::LOGGERDEF,
                        LevelFilter::Info,
                        &[file],
                    );
                } else {
                    Log::Dump(
                        "Failure writing timestamp file: {}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        LevelFilter::Error,
                        &[writeResult.err().unwrap().to_string().as_str()],
                    );
                }
            }
        } else {
            Log::Dump(
                "JSON serialization error: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                LevelFilter::Error,
                &[serializedResult.err().unwrap().to_string().as_str()],
            );
        }
    }

    result
}
