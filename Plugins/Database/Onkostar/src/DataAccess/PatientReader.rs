/// Represents a unique identifier for a patient, used for referencing and handling patient-related data.
///
/// This type is imported from the `Handling` module and is typically used to uniquely distinguish
/// patients within the system, ensuring correct association of medical records and other data.
///
/// # Examples
///
/// ```
/// let patient_id = PatientIdentifier::new("12345");
/// ```
use super::Handling::PatientIdentifier;
use log::LevelFilter;
use serde::{ Deserialize, Serialize };
use std::str::FromStr;
use welds::connections::mysql::MysqlClient;
use Common::Logging::Logger::Log;

const TIMESTAMP_FILE: &'static str = "timestamp.json";

/// Struct that safes information about the last change in onkostar, the path of the timestamp-file and the pizlist
#[derive(Default, Debug, Clone, Serialize)]
pub(crate) struct PatientReader {
    pub identifier: PatientIdentifier,
}

impl PatientReader {
    /// Function that get the data for each attribute
    ///
    /// # Return
    ///
    /// * `Self`- as type Patientidentifier
    pub(crate) fn get_patientIdentifier(
        connectionResult: &mut MysqlClient,
        limitation: u16,
        timestampfileResult: &anyhow::Result<String, ()>,
        pizlist: Option<&String>
    ) -> anyhow::Result<Self, ()> {
        let mut pizlistData = Vec::default();
        let mut timestampData = String::default();
        let mut timestampFile = String::default();
        let mut precalculatedTimestamp = chrono::NaiveDateTime::default();

        if let Some(list) = pizlist {
            pizlistData = list
                .split(',')
                .map(|s| s.trim().to_string())
                .collect();
        } else {
            let metadataResult = super::Transform::get_meta_data(
                connectionResult,
                limitation,
                timestampfileResult
            );
            if metadataResult.as_ref().is_ok() {
                timestampData = metadataResult.as_ref().unwrap().clone();
                precalculatedTimestamp = chrono::NaiveDateTime
                    ::from_str(timestampData.as_str())
                    .unwrap();

                let pizlistResult = super::Transform::get_piz_list(
                    connectionResult,
                    limitation,
                    timestampfileResult,
                    precalculatedTimestamp
                );
                if pizlistResult.is_ok() {
                    pizlistData = pizlistResult.unwrap();
                }
            } else {
                Log::Dump(
                    "Metainformation: {}.",
                    Common::Logging::LogConstants::LOGGERDEF,
                    LevelFilter::Warn,
                    &[metadataResult.err().as_ref().unwrap().as_str()]
                );
            }
        }

        if !pizlistData.is_empty() {
            if let Ok(timestampfile) = timestampfileResult {
                timestampFile = timestampfile.clone();
                Log::Dump(
                    "Metainformation: Timestamp file for client set to '{}'.",
                    Common::Logging::LogConstants::LOGGERDEF,
                    LevelFilter::Info,
                    &[timestampFile.as_str()]
                );
            }

            return Ok(Self {
                identifier: PatientIdentifier {
                    precalulatedTimestamp: precalculatedTimestamp,
                    timestamp: timestampData,
                    timestampfile: timestampFile.clone(),
                    pizlist: pizlistData,
                },
            });
        }

        Err(())
    }
}

/// Actual struct that is sent to th etl-server, with the information of the struct PatientIdentifier
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Patients {
    pub identifier: PatientIdentifier,
}

impl Patients {
    /// Function that get the data of the struct patientIdentifier for each identifier. Parse the struct into a string, so it can be sent to the etl-server
    ///
    /// # Return
    ///
    /// * `patients` - as `String`
    pub(crate) fn get_patients(
        totals: &mut usize,
        limitation: u16,
        connectionResult: &mut MysqlClient,
        timestampfileResult: &anyhow::Result<String, ()>,
        precalculatedtimestamp: &mut chrono::NaiveDateTime,
        pizlist: Option<&String>
    ) -> anyhow::Result<Self, ()> {
        *totals = 0;

        let patientsresult = PatientReader::get_patientIdentifier(
            connectionResult,
            limitation,
            timestampfileResult,
            pizlist
        );
        if let Ok(patients) = patientsresult {
            *totals = patients.identifier.pizlist.len();

            let data = Patients {
                identifier: patients.identifier,
            };

            *precalculatedtimestamp = data.identifier.precalulatedTimestamp;

            return Ok(data);
        }

        Err(())
    }
}

pub(crate) fn loadPizList(
    limitation: u16,
    pizlistArg: Option<&String>,
    connectionResult: &mut MysqlClient
) -> Option<String> {
    let mut totals: usize = 0;
    let ref mut precalculatedTimestamp = chrono::NaiveDateTime::default();
    let timestamppath = UseCases::GetPluginDatabaseConfigPath("Onkostar");
    let absolute_path = timestamppath.join(TIMESTAMP_FILE.to_string());
    let ref timestampfileResult: anyhow::Result<String, ()> = Ok(
        absolute_path.as_os_str().to_str().unwrap().to_string()
    );

    let patientsResult = Patients::get_patients(
        &mut totals,
        limitation,
        connectionResult,
        timestampfileResult,
        precalculatedTimestamp,
        pizlistArg
    );

    if let Ok(patients) = patientsResult.as_ref() {
        let patientsResult = serde_json::to_string(&patients);
        if let Ok(patientsJson) = patientsResult {
            return Some(patientsJson);
        }
    }

    None
}

// pub(crate) fn _loadPatientPayload(
//     piz: Option<&String>,
//     connectionResult: &mut MysqlClient,
// ) -> Option<String> {
//     let result = super::Transform::_get_validated_data(piz, connectionResult);
//     if let Ok(data) = result {
//         return Some(data);
//     }

//     None
// }
