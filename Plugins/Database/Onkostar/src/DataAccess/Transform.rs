//! Transformation of the piz-list in a json-format.
//! For each piz in the piz-list get the relevant data per patient and transform it in a json format.
//! Check the data against the json validator which is implemneted as a singelton, so just validate data will be returned

/// External crate import for `serde`, a framework for serializing and deserializing Rust data structures efficiently and generically.
///
/// This import enables the use of `serde`'s traits and macros within this module, facilitating data transformation and interoperability.
extern crate serde;
extern crate serde_derive;
extern crate serde_json;

use crate::InternalData::{Clinical::Stammdaten, Scheme::MetaData};
use anyhow::Result;
use chrono::NaiveDateTime;
use log::LevelFilter;
use serde_derive::Serialize;
use serde_json::Value;
use welds::connections::mysql::MysqlClient;
use Common::Logging::Logger::Log;
use JsonSchemaFactory::get_json_schema;

/// Function to get the relevant piz in a json format
///
///  # Return
///
/// * `Ok(pizlist_as_json)`- if function  `laod_piz_list` is ok
/// * `Err("Could not return pizlist")` - if function  `load_piz_list` is not ok
pub fn get_piz_list(
    connectionResult: &mut MysqlClient,
    limitation: u16,
    timestampfileResult: &anyhow::Result<String, ()>,
    calculatedTimestamp: NaiveDateTime,
) -> Result<Vec<String>, String> {
    Log::Dump(
        "Begin function {}",
        Common::Logging::LogConstants::LOGGERDEF,
        LevelFilter::Debug,
        &["get_piz_list"],
    );

    let mut vector: Vec<String> = Vec::new();
    let mut error = String::default();

    let pizlist_result = crate::InternalData::PizList::load_piz_list(
        connectionResult,
        limitation,
        timestampfileResult,
        calculatedTimestamp,
    );
    let result = pizlist_result.is_ok();

    if result {
        vector = pizlist_result
            .unwrap()
            .pizlist
            .into_iter()
            .map(|item| item.unwrap())
            .collect::<Vec<String>>();

        Log::Dump(
            "Read patient id of {} patient(s).",
            Common::Logging::LogConstants::LOGGERDEF,
            LevelFilter::Info,
            &[vector.len().to_string().as_str()],
        );
    //                , HelperFunctions::iterable_to_str(vector.iter()).as_str()]);
    } else {
        error = pizlist_result.as_ref().err().unwrap().to_string();
    }

    Log::Dump(
        "End function {}",
        Common::Logging::LogConstants::LOGGERDEF,
        LevelFilter::Debug,
        &["get_piz_list"],
    );

    if result {
        return Ok(vector);
    }

    Err(error)
}

/// Function to get the metadata in a String format
///
///  # Return
///
/// * `Ok(metadata_as_string)`- if function  `load_meta_data` is ok
/// * `Err("Could not return metadata")` - if function  `load_meta_data` is not ok
pub fn get_meta_data(
    connectionResult: &mut MysqlClient,
    limitation: u16,
    timestampfileResult: &anyhow::Result<String, ()>,
) -> Result<String, String> {
    let metadata = MetaData::load_meta_data(connectionResult, limitation, timestampfileResult);
    if metadata.is_ok() {
        let data = metadata.unwrap();
        let metadata_as_json = data.unwrap().format("%Y-%m-%dT%H:%M:%S").to_string();
        return Ok(metadata_as_json);
    } else {
        return Err(metadata.err().unwrap());
    }
}

/// Struct that has the complete data per patient by calling each models
#[derive(Debug, Clone, Serialize)]
pub struct DataPerPatient {
    pub Stammdaten: Option<Stammdaten>,
    // pub Einwilligung: Option<Einwilligung>,
    // pub MTBBehandlungsEpisode: Option<MTBBehandlungsEpisode>,
    // pub Diagnosen: Option<Vec<Diagnosen>>,
}

impl DataPerPatient {
    /// Function that implement struct DataPerPatient to get the complete data from the models per patient and transform it in a json format
    ///
    /// # Argument
    ///
    /// * `piz` - Patient-ID as `Option<String>`, becasue the ID is defined as nullable in the database
    ///
    /// # Return
    ///
    /// * `Ok(data_as_json)` - if Patient-ID is not null
    /// * `Ok(data_as_json)`- if Patient-ID is null
    // pub fn get_data_per_patient(
    //     piz: Option<&String>,
    //     connectionResult: &mut MysqlClient,
    // ) -> Result<String, String> {
    //     Log::Dump(
    //         "Begin function {}",
    //         Common::Logging::LogConstants::LOGGERDEF,
    //         LevelFilter::Debug,
    //         &["get_data_per_patient"],
    //     );

    //     let mut result = false;
    //     let mut error = String::default();
    //     let mut jsondata = String::default();

    //     if piz.is_some() {
    //         let mut stammdaten_option = None;
    //         // let mut einwilligung_option = None;
    //         // let mut mtbbehandlungsepisode_option = None;
    //         // let mut diagnosen_option = None;

    //         let stammdaten_result = Stammdaten::load_data_models(piz, None, connectionResult);
    //         if let Ok(stammdaten) = stammdaten_result {
    //             stammdaten_option = Some(stammdaten);
    //         } else {
    //             error = stammdaten_result.as_ref().err().unwrap().to_string();
    //         }

    //         result = stammdaten_option.is_some();
    //         if result {
    //             let data = DataPerPatient {
    //                 Stammdaten: stammdaten_option,
    //                 // Einwilligung: einwilligung_option,
    //                 // MTBBehandlungsEpisode: mtbbehandlungsepisode_option,
    //                 // Diagnosen: diagnosen_option,
    //             };

    //             let data_as_json_result = serde_json::to_string(&data);
    //             result = data_as_json_result.is_ok();

    //             if result {
    //                 jsondata = data_as_json_result.unwrap();
    //             } else {
    //                 error = data_as_json_result.as_ref().err().unwrap().to_string();
    //             }
    //         }
    //         // if result {
    //         //     let mut einwilligung_result =
    //         //         Einwilligung::load_data_models(piz, pdata, None, connectionResult);
    //         //     if let Ok(einwilligung) = einwilligung_result.as_mut() {
    //         //         let consent = true;
    //         //         // if let Some(status) = einwilligung.status {
    //         //         //     consent = !status;
    //         //         // }
    //         //         einwilligung.status = Some(consent);
    //         //         einwilligung_option = Some(einwilligung.clone());
    //         //     } else {
    //         //         error = einwilligung_result.as_ref().err().unwrap().to_string();
    //         //     }
    //         // }

    //         // result = result && einwilligung_option.is_some();
    //         // if result {
    //         //     if pdata.is_some() {
    //         //         let msg: &'static str = HelperFunctions::to_static_str(format!(
    //         //             "loading MTB treatment episode for PID: {}",
    //         //             pizStr
    //         //         ));
    //         //         ProgressInfo::SetMessage(pdata.unwrap(), msg);
    //         //     }

    //         //     let mtbbehandlungsepisode_result =
    //         //         MTBBehandlungsEpisode::load_data_models(piz, pdata, None, connectionResult);
    //         //     if let Ok(mtbbehandlungsepisode) = mtbbehandlungsepisode_result {
    //         //         mtbbehandlungsepisode_option = Some(mtbbehandlungsepisode);
    //         //     } else {
    //         //         error = mtbbehandlungsepisode_result
    //         //             .as_ref()
    //         //             .err()
    //         //             .unwrap()
    //         //             .to_string();
    //         //     }
    //         // }

    //         // result = result && mtbbehandlungsepisode_option.is_some();
    //         // if result {
    //         //     if pdata.is_some() {
    //         //         let msg: &'static str = HelperFunctions::to_static_str(format!(
    //         //             "loading diagnose(s) for PID: {}",
    //         //             pizStr
    //         //         ));
    //         //         ProgressInfo::SetMessage(pdata.unwrap(), msg);
    //         //     }

    //         //     let diagnosen_result = Diagnosen::load_data_models(
    //         //         piz,
    //         //         pdata,
    //         //         mtbbehandlungsepisode_option.as_ref().unwrap().anmeldedatum,
    //         //         connectionResult,
    //         //     );

    //         //     if let Ok(diagnosen) = diagnosen_result {
    //         //         diagnosen_option = Some(diagnosen);
    //         //     } else {
    //         //         error = diagnosen_result.as_ref().err().unwrap().to_string();
    //         //     }
    //         // }

    //         // result = result && diagnosen_option.is_some();
    //         // if result {
    //         //     let data = DataPerPatient {
    //         //         Stammdaten: stammdaten_option,
    //         //         Einwilligung: einwilligung_option,
    //         //         MTBBehandlungsEpisode: mtbbehandlungsepisode_option,
    //         //         Diagnosen: diagnosen_option,
    //         //     };

    //         //     let data_as_json_result = serde_json::to_string(&data);
    //         //     result = data_as_json_result.is_ok();

    //         //     if result {
    //         //         jsondata = data_as_json_result.unwrap();
    //         //     } else {
    //         //         error = data_as_json_result.as_ref().err().unwrap().to_string();
    //         //     }
    //         // }
    //     }

    //     Log::Dump(
    //         "End function {}",
    //         Common::Logging::LogConstants::LOGGERDEF,
    //         LevelFilter::Debug,
    //         &["get_data_per_patient"],
    //     );

    //     if result {
    //         return Ok(jsondata);
    //     }

    //     Err(error)
    // }

    /// Function that implement struct DataPerPatient to validate the data per patient against the json schema.
    ///
    /// # Arguments
    ///
    /// * `piz_as_value` - Patient-ID to validate the data for each patient against the schema that is defined as Value
    ///
    /// # Return
    ///
    /// * `true` - if valid
    /// * `false` - if not valid
    pub fn validate_data(data_as_value: Value, piz: Option<&String>) -> Result<(), String> {
        Log::Dump(
            "Begin function {}",
            Common::Logging::LogConstants::LOGGERDEF,
            LevelFilter::Debug,
            &["validate_data"],
        );

        let validationtext: &str;
        let levelfilter: LevelFilter;

        let mut validationresult = false;
        let mut error = String::default();
        let schema_file = get_json_schema();

        let mut scope = valico::json_schema::Scope::new();
        let schemeResult = scope.compile_and_return(schema_file, true);
        if let Ok(scheme) = schemeResult {
            validationresult = scheme.validate(&data_as_value).is_valid();
        } else {
            error = schemeResult.as_ref().err().unwrap().to_string();
        }

        if validationresult {
            validationtext = "has been done successfully";
            levelfilter = LevelFilter::Info;
        } else {
            validationtext = "has been failed";
            levelfilter = LevelFilter::Error;
        }

        if piz.is_some() {
            Log::Dump(
                "Data validation for id ({}) {}.",
                Common::Logging::LogConstants::LOGGERDEF,
                levelfilter,
                &[piz.unwrap().as_str(), validationtext],
            );
        } else {
            Log::Dump(
                "Data validation {}.",
                Common::Logging::LogConstants::LOGGERDEF,
                levelfilter,
                &[validationtext],
            );
        }

        Log::Dump(
            "End function {}",
            Common::Logging::LogConstants::LOGGERDEF,
            LevelFilter::Debug,
            &["validate_data"],
        );

        if validationresult {
            return Ok(());
        }

        Err(error)
    }
}

/// Function to return the validated data per patient
///
/// # Argument
///
/// * `piz` - Patient-ID as `Option<String>` that defines the patient in Onkostar
///
/// # Return
///
/// * `Ok(data_per_patient)` - as String if function  `validate_data` is true
/// * `Err("Could not validate data per patient")` - if function  `validate_data` is false
// pub fn _get_validated_data(
//     piz: Option<&String>,
//     connectionResult: &mut MysqlClient,
// ) -> Result<String, String> {
//     Log::Dump(
//         "Begin function {}",
//         Common::Logging::LogConstants::LOGGERDEF,
//         LevelFilter::Debug,
//         &["get_validated_data"],
//     );

//     let mut result = false;
//     let mut error = String::default();
//     let mut resultdata = String::default();

//     let data_per_patient_result = DataPerPatient::get_data_per_patient(piz, connectionResult);
//     if let Ok(data_per_patient) = data_per_patient_result {
//         let data_as_value_result = serde_json::from_str(data_per_patient.as_str());
//         if let Ok(data_as_value) = data_as_value_result {
//             let validate_result = DataPerPatient::validate_data(data_as_value, piz);
//             result = validate_result.is_ok();
//             if result {
//                 resultdata = data_per_patient;
//             } else {
//                 error = validate_result.as_ref().err().unwrap().to_string();
//             }
//         } else {
//             error = data_as_value_result.as_ref().err().unwrap().to_string();
//         }
//     } else {
//         error = data_per_patient_result.as_ref().err().unwrap().to_string();
//     }

//     Log::Dump(
//         "End function {}",
//         Common::Logging::LogConstants::LOGGERDEF,
//         LevelFilter::Debug,
//         &["get_validated_data"],
//     );

//     if result {
//         return Ok(resultdata);
//     }

//     Err(error)
// }

/// Struct for the json schema file
pub struct JsonSchema {
    pub schema_file: String,
}

impl JsonSchema {
    /// Function to create a new object of struct JsonSchema
    ///
    /// # Return
    ///
    /// * `JsonSchema` - with argument schema_file
    pub fn new() -> Self {
        JsonSchema {
            schema_file: String::new(),
        }
    }
    /// Function that implement stuct JsonSchema to read the jsonschema-file and transform it in a json format
    ///
    /// # Arguments
    ///
    /// * `JsonSchema` - as self
    /// * `contents` - as String that is the content of the jsonschema-file
    ///
    /// # Return
    ///
    /// * `Ok(schema_file)` - as Value so that the validation is possible
    /// * `Err("Failed to read json schema")` - if transforming to json is not ok
    pub fn read_json_schema(self, contents: String) -> Result<Value, String> {
        let schema_file = serde_json::from_str(&contents);
        if schema_file.is_ok() {
            return Ok(schema_file.unwrap());
        } else {
            return Err("Failed to read json schema".to_string());
        }
    }
}

/// Singelton for the JsonSchema
pub mod JsonSchemaFactory {
    use crate::DataAccess::Transform::JsonSchema;
    use crate::InternalData::DataSchemes;
    use log::LevelFilter;
    use serde_json::Value;
    use std::sync::{Mutex, OnceLock};
    use Common::Logging::Logger::Log;

    struct SingletonReader {
        inner: Mutex<Value>,
    }

    ///Function to create the singelton for the configuration
    ///
    /// # Arguemnts
    ///
    /// * `contents` - as `String` that is the content of the configuration-file
    ///
    /// # Return
    ///
    /// * `getInstance`
    fn getInstance(contents: String) -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(JsonSchema::new().read_json_schema(contents).unwrap()),
        })
    }

    /// Function to call the SingeltonReader and initialze the json schema. Function that is called in the main as a command line argument
    ///
    /// # Argument
    ///
    /// * `contents`  - as String that is the content of the jsonschema-file
    ///
    /// # Return
    ///
    /// * `Ok(singelton_for_schema)` - if reading file is ok
    /// * `Err("Failed to initialize it")`- if reading file is not ok
    pub fn init_json_schema() -> Result<Value, String> {
        Log::Dump(
            "Begin function {}",
            Common::Logging::LogConstants::LOGGERDEF,
            LevelFilter::Debug,
            &["init_json_schema"],
        );

        let resourcefile = DataSchemes::ClinicalDataAsset::get(DataSchemes::CLINICALDATA).unwrap();
        let contents_schema = std::str::from_utf8(&resourcefile.data).unwrap().to_string();

        let s = getInstance(contents_schema);
        if s.inner.lock().is_ok() {
            let singelton_for_schema = s.inner.lock().unwrap().to_owned();
            Log::Dump(
                "End function {} with return {}",
                Common::Logging::LogConstants::LOGGERDEF,
                LevelFilter::Debug,
                &["init_json_schema", "Schema as value"],
            );
            return Ok(singelton_for_schema);
        } else {
            Log::Dump(
                "Failed function {}",
                Common::Logging::LogConstants::LOGGERDEF,
                LevelFilter::Error,
                &["init_json_schema"],
            );
            return Err("Failed to initialize json schema".to_string());
        }
    }

    /// Getter-Function for the jsonschema-file to read it from all over the code.
    ///
    /// # Return
    ///
    /// * `jsonschema_as_value` - to validate it against the data
    pub fn get_json_schema() -> Value {
        let s = getInstance("".to_string());
        let jsonschema_as_value = s.inner.lock().unwrap().to_owned();

        return jsonschema_as_value;
    }
}
