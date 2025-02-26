use std::path::PathBuf;

use chrono::NaiveDateTime;
use log::LevelFilter;
use serde::{Deserialize, Serialize};
use welds::connections::mysql::MysqlClient;
use Common::{
    Database::MySql::{
        ConfigFactory, ConnectionFactory::fetchData, Engine::QueryFactory::BuildSqlExpression,
    },
    Helper::Functions::readfiletostring,
};
use Scheme::{MetaData, ResultData};
use SqlScripts::LIMIT;

//pub(crate) mod Access;
pub(crate) mod Clinical;
pub(crate) mod Scheme;

pub mod DataSchemes {
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "schemes/"]
    pub(crate) struct ClinicalDataAsset;

    pub(crate) const CLINICALDATA: &'static str = "dbclinicalcore.json";
}

pub(crate) mod SqlScripts {
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "sqlscripts/"]
    pub(crate) struct Assets;

    pub(crate) const LIMIT: &'static str = "Limit.sql";
    pub(crate) const PIZ_LIST: &'static str = "Pizlist.sql";
    pub(crate) const WHERECLAUSE_PATIENT_ID: &'static str = "WhereClausePatientID.sql";
    pub(crate) const WHERECLAUSE_GE_CHANGED: &'static str = "WhereClauseGEChanged.sql";
    pub(crate) const WHERECLAUSE_GT_CHANGED: &'static str = "WhereClauseGTChanged.sql";
    pub(crate) const WHERECLAUSE_GT_CREATED: &'static str = "WhereClauseGTCreated.sql";
    pub(crate) const WHERECLAUSE_LE_CREATED_OR_CHANGED: &'static str =
        "WhereClauseLECreatedORChanged.sql";
    pub(crate) const WHERECLAUSE_BETWEEN_CREATED_OR_CHANGED: &'static str =
        "WhereClauseBetweenCreateORChanged.sql";

    // diesel::table! {
    //     resultData(id) {
    //         id -> Integer,
    //         piz -> Nullable<Varchar>,
    //         conferencedate -> Nullable<Date>,
    //         consentdate -> Nullable<Date>,
    //         created -> Nullable<Datetime>,
    //         changed -> Nullable<Datetime>,
    //         consented -> Nullable<Bool>,
    //         deleted -> Nullable<Bool>,
    //     }
    // }
}

/// Model TimeStamp to safe the last change in Onkostar  
#[derive(Debug, PartialEq, Clone, Deserialize)]
pub struct TimeStamp {
    pub timestamp: Option<NaiveDateTime>,
}

/// Model PizList that safes all relevant piz in a vector for the upload. If a patient reject the documentation the piz isn't available in the piz-list
#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize)]
pub struct PizList {
    pub pizlist: Vec<Option<String>>,
}

impl PizList {
    fn Convert(resultData: &Vec<ResultData>) -> anyhow::Result<Self, sqlx::Error> {
        let mut data = PizList::default();

        if !resultData.is_empty() {
            for resultdata in resultData.iter() {
                data.pizlist.push(resultdata.piz.clone());
            }
        }

        if !data.pizlist.is_empty() {
            return Ok(data);
        }

        Err(sqlx::Error::PoolTimedOut)
    }

    /// Function to get the Patient-ID's from the patients from the database, who consent to the tumor documentation.
    /// To avoid to load all patients again and again, a timestamp (last change of all relevant patients in Onkostar) is read from a file and just patients after this datetime will be selected
    /// If there is no file with a timestamp, all patients will be selected
    /// It's possible that there are no changes in patients or new patients after a specific timestamp. So then there is a empty pizlist
    ///
    /// # Return
    ///
    /// * `Ok(list)` - as the struct PizList, filled with a vector of piz when timestamp is none
    /// * `Ok(list)` - as the struct PizList, filled with a vector of piz of the patients that are changed or created in onkostar after the timestamp
    /// * `Ok(list)` - as the struct PizList, filled with a empty vector because there are no new patient after the timestamp
    /// * `Err("Could not load piz list")` - if loading the piz from the database failed
    /// * `Err("Timestamp is in the future")` - if the timestamp is in the future
    pub fn load_piz_list(
        connectionResult: &mut MysqlClient,
        timestampfileResult: &anyhow::Result<String, ()>,
        calculatedTimestamp: NaiveDateTime,
    ) -> Result<PizList, String> {
        Common::Logging::Logger::Log::Dump(
            "Begin function {}",
            Common::Logging::LogConstants::LOGGERDEF,
            LevelFilter::Debug,
            &["load_piz_list"],
        );

        let mut timestampFile: PathBuf = PathBuf::from(String::default());

        if let Ok(timestampfile) = timestampfileResult {
            timestampFile = PathBuf::from(timestampfile);
        }

        let mySqlCalculatedDatetimeStr =
            calculatedTimestamp.format("%Y-%m-%d %H:%M:%S").to_string();

        if !timestampFile.exists() {
            let ref resourceOption =
                SqlScripts::Assets::get(SqlScripts::WHERECLAUSE_LE_CREATED_OR_CHANGED);
            if let Some(resource) = resourceOption.as_ref() {
                let ref expression = std::str::from_utf8(resource.data.as_ref())
                    .unwrap()
                    .to_string();
                let whereClauseResultResult =
                    BuildSqlExpression(Some(expression), vec![mySqlCalculatedDatetimeStr.as_str()]);
                if let Ok(whereClause) = whereClauseResultResult.as_ref() {
                    let ref resourceOption = SqlScripts::Assets::get(SqlScripts::PIZ_LIST);
                    if let Some(resource) = resourceOption.as_ref() {
                        let ref expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        let results = fetchData::<ResultData>(
                            Some(expression),
                            Some(whereClause),
                            None,
                            connectionResult,
                        );
                        if let Ok(resultdata) = results.as_ref() {
                            let list = PizList::Convert(resultdata);
                            if list.is_ok() {
                                Common::Logging::Logger::Log::Dump(
                                    "End function {} with return {} without timestamp",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    LevelFilter::Debug,
                                    &["load_piz_list", "data_piz_list"],
                                );

                                return Ok(list.unwrap());
                            }
                        }
                    }
                }
            }
        } else {
            let path_timestamp = timestampFile;
            let contents = readfiletostring(path_timestamp);
            let t = contents.as_ref().unwrap();
            let naivedate_time: Result<TimeStamp, serde_json::Error> =
                serde_json::from_str::<TimeStamp>(t.as_str());
            let timestamp = naivedate_time.as_ref().unwrap().timestamp.unwrap();
            let now = chrono::Utc::now().naive_utc();
            let mySqlDatetimeStr = timestamp.format("%Y-%m-%d %H:%M:%S").to_string();

            if timestamp > now {
                return Err("Timestamp is in the future".to_string());
            }

            let ref resourceOption =
                SqlScripts::Assets::get(SqlScripts::WHERECLAUSE_BETWEEN_CREATED_OR_CHANGED);
            if let Some(resource) = resourceOption.as_ref() {
                let ref expression = std::str::from_utf8(resource.data.as_ref())
                    .unwrap()
                    .to_string();
                let whereClauseResultResult = BuildSqlExpression(
                    Some(expression),
                    vec![
                        mySqlDatetimeStr.as_str(),
                        mySqlCalculatedDatetimeStr.as_str(),
                    ],
                );
                if let Ok(whereClause) = whereClauseResultResult.as_ref() {
                    let mut loadingOk = false;
                    let ref resourceOption =
                        SqlScripts::Assets::get(SqlScripts::WHERECLAUSE_BETWEEN_CREATED_OR_CHANGED);
                    if let Some(resource) = resourceOption.as_ref() {
                        let ref expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        let results = fetchData::<ResultData>(
                            Some(expression),
                            Some(whereClause),
                            None,
                            connectionResult,
                        );
                        if let Ok(resultdata) = results.as_ref() {
                            let list = PizList::Convert(resultdata);
                            loadingOk = list.is_ok();
                            if loadingOk {
                                Common::Logging::Logger::Log::Dump(
                                    "End function {} with return {} without timestamp",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    LevelFilter::Debug,
                                    &["load_piz_list", "data_piz_list"],
                                );

                                return Ok(list.unwrap());
                            }
                        }

                        if !loadingOk {
                            let ref resourceOption =
                                SqlScripts::Assets::get(SqlScripts::WHERECLAUSE_GE_CHANGED);
                            if let Some(resource) = resourceOption.as_ref() {
                                let ref expression = std::str::from_utf8(resource.data.as_ref())
                                    .unwrap()
                                    .to_string();
                                let whereClauseResultResult = BuildSqlExpression(
                                    Some(expression),
                                    vec![mySqlCalculatedDatetimeStr.as_str()],
                                );
                                if let Ok(whereClause) = whereClauseResultResult.as_ref() {
                                    let ref resourceOption =
                                        SqlScripts::Assets::get(SqlScripts::PIZ_LIST);
                                    if let Some(resource) = resourceOption.as_ref() {
                                        let ref expression =
                                            std::str::from_utf8(resource.data.as_ref())
                                                .unwrap()
                                                .to_string();
                                        let results = fetchData::<ResultData>(
                                            Some(expression),
                                            Some(whereClause),
                                            None,
                                            connectionResult,
                                        );
                                        if let Ok(resultdata) = results.as_ref() {
                                            let list = PizList::Convert(resultdata);
                                            if list.is_ok() {
                                                Common::Logging::Logger::Log::Dump(
                                                    "End function {} with return {} without timestamp",
                                                    Common::Logging::LogConstants::LOGGERDEF,
                                                    LevelFilter::Debug,
                                                    &["load_piz_list", "data_piz_list"],
                                                );

                                                return Ok(list.unwrap());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(PizList::default())
    }
}

impl MetaData {
    fn Convert(resultData: &Vec<ResultData>) -> anyhow::Result<Vec<Self>, sqlx::Error> {
        let mut dataVec = Vec::new();
        if !resultData.is_empty() {
            for resultdata in resultData.iter() {
                let data = MetaData {
                    piz: resultdata.piz.clone(),
                    angelegt_am: resultdata.created,
                    geandert_am: resultdata.changed,
                };
                dataVec.push(data);
            }
        }

        if !dataVec.is_empty() {
            return Ok(dataVec.clone());
        }

        Err(sqlx::Error::PoolTimedOut)
    }

    /// Function that load the meta data, like the date of the creation of each patient and the date of change
    ///
    /// # Return
    ///
    /// * `Ok(s.geandert_am)` - if there is a later change of a existing patient instead of a new patient
    /// * `Ok(s.angelegt_am)` - if the last change is a new patient
    /// * `Err("Could not load meta data")` - if loading metadata from the database failed
    pub fn load_meta_data(
        connectionResult: &mut MysqlClient,
        timestampfileResult: &anyhow::Result<String, ()>,
    ) -> Result<Option<NaiveDateTime>, String> {
        Common::Logging::Logger::Log::Dump(
            "Begin function {}",
            Common::Logging::LogConstants::LOGGERDEF,
            LevelFilter::Debug,
            &["load_meta_data"],
        );

        let connector = connectionResult;

        let mut timestampFile: PathBuf = PathBuf::from(String::default());

        if let Ok(timestampfile) = timestampfileResult {
            timestampFile = PathBuf::from(timestampfile);
        }

        if !timestampFile.exists() {
            let ref resourceOption = SqlScripts::Assets::get(SqlScripts::LIMIT);
            if let Some(resource) = resourceOption.as_ref() {
                let ref expression = std::str::from_utf8(resource.data.as_ref())
                    .unwrap()
                    .to_string();
                let configResult = ConfigFactory::get();
                if let Ok(config) = configResult {
                    let limitationResult = BuildSqlExpression(
                        Some(expression),
                        vec![config.limit_patients.to_string().as_str()],
                    );
                    if let Ok(limitaion) = limitationResult {
                        let ref resourceOption = SqlScripts::Assets::get(SqlScripts::PIZ_LIST);
                        if let Some(resource) = resourceOption.as_ref() {
                            let ref expression = std::str::from_utf8(resource.data.as_ref())
                                .unwrap()
                                .to_string();
                            let results = fetchData::<ResultData>(
                                Some(expression),
                                None,
                                Some(limitaion).as_ref(),
                                connector,
                            );
                            if let Ok(resultdata) = results.as_ref() {
                                let metadata = MetaData::Convert(resultdata);
                                if metadata.is_ok() {
                                    let s = metadata.as_ref().unwrap().last();

                                    if s.is_some() && s.as_ref().unwrap().angelegt_am.is_some() {
                                        Common::Logging::Logger::Log::Dump(
                                            "End function {} with return {}",
                                            Common::Logging::LogConstants::LOGGERDEF,
                                            LevelFilter::Debug,
                                            &["load_meta_data", "metadata angelegt_am"],
                                        );

                                        return Ok(s.unwrap().angelegt_am);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            let path_timestamp = timestampFile;
            let contents = readfiletostring(path_timestamp);
            let t = contents.as_ref().unwrap();
            let naivedate_timeResult: Result<TimeStamp, serde_json::Error> =
                serde_json::from_str::<TimeStamp>(t.as_str());
            if let Ok(naivedate_time) = naivedate_timeResult.as_ref() {
                let timestamp = naivedate_time.timestamp.unwrap();
                let mySqlDatetimeStr = timestamp.format("%Y-%m-%d %H:%M:%S").to_string();

                let ref resourceOption = SqlScripts::Assets::get(LIMIT);
                if let Some(resource) = resourceOption.as_ref() {
                    let ref expression = std::str::from_utf8(resource.data.as_ref())
                        .unwrap()
                        .to_string();
                    let configResult = Common::Database::MySql::ConfigFactory::get();
                    if let Ok(config) = configResult {
                        let limitationResult = BuildSqlExpression(
                            Some(expression),
                            vec![config.limit_patients.to_string().as_str()],
                        );
                        if let Ok(limitaion) = limitationResult.as_ref() {
                            let ref resourceOption =
                                SqlScripts::Assets::get(SqlScripts::WHERECLAUSE_GT_CREATED);
                            if let Some(resource) = resourceOption.as_ref() {
                                let ref expression = std::str::from_utf8(resource.data.as_ref())
                                    .unwrap()
                                    .to_string();
                                let whereClauseResultResult = BuildSqlExpression(
                                    Some(expression),
                                    vec![mySqlDatetimeStr.as_str()],
                                );
                                if let Ok(whereClause) = whereClauseResultResult.as_ref() {
                                    let mut loadingOk = false;

                                    let ref resourceOption =
                                        SqlScripts::Assets::get(SqlScripts::PIZ_LIST);
                                    if let Some(resource) = resourceOption.as_ref() {
                                        let ref expression =
                                            std::str::from_utf8(resource.data.as_ref())
                                                .unwrap()
                                                .to_string();
                                        let results = fetchData::<ResultData>(
                                            Some(expression),
                                            Some(whereClause),
                                            Some(limitaion),
                                            connector,
                                        );
                                        if let Ok(resultdata) = results.as_ref() {
                                            let metadata = MetaData::Convert(resultdata);
                                            loadingOk = metadata.is_ok();
                                            if loadingOk {
                                                let s = metadata.as_ref().unwrap().last();
                                                loadingOk = s.is_some()
                                                    && s.as_ref().unwrap().angelegt_am.is_some();

                                                if loadingOk {
                                                    Common::Logging::Logger::Log::Dump(
                                                        "End function {} with return {}",
                                                        Common::Logging::LogConstants::LOGGERDEF,
                                                        LevelFilter::Debug,
                                                        &["load_meta_data", "metadata angelegt_am"],
                                                    );

                                                    return Ok(s.unwrap().angelegt_am);
                                                }
                                            }
                                        }

                                        if !loadingOk {
                                            let ref resourceOption = SqlScripts::Assets::get(
                                                SqlScripts::WHERECLAUSE_GT_CHANGED,
                                            );
                                            if let Some(resource) = resourceOption.as_ref() {
                                                let ref expression =
                                                    std::str::from_utf8(resource.data.as_ref())
                                                        .unwrap()
                                                        .to_string();
                                                let whereClauseResultResult = BuildSqlExpression(
                                                    Some(expression),
                                                    vec![mySqlDatetimeStr.as_str()],
                                                );
                                                if let Ok(whereClause) =
                                                    whereClauseResultResult.as_ref()
                                                {
                                                    let ref resourceOption =
                                                        SqlScripts::Assets::get(
                                                            SqlScripts::PIZ_LIST,
                                                        );
                                                    if let Some(resource) = resourceOption.as_ref()
                                                    {
                                                        let ref expression = std::str::from_utf8(
                                                            resource.data.as_ref(),
                                                        )
                                                        .unwrap()
                                                        .to_string();

                                                        let results = fetchData::<ResultData>(
                                                            Some(expression),
                                                            Some(whereClause),
                                                            Some(limitaion),
                                                            connector,
                                                        );
                                                        if let Ok(resultdata) = results.as_ref() {
                                                            let metadata =
                                                                MetaData::Convert(resultdata);
                                                            if metadata.is_ok() {
                                                                let s = metadata
                                                                    .as_ref()
                                                                    .unwrap()
                                                                    .last();

                                                                if s.is_some()
                                                                    && s.as_ref()
                                                                        .unwrap()
                                                                        .geandert_am
                                                                        .is_some()
                                                                {
                                                                    Common::Logging::Logger::Log::Dump(
                                                                        "End function {} with return {}",
                                                                        Common::Logging::LogConstants::LOGGERDEF,
                                                                        LevelFilter::Debug,
                                                                        &["load_meta_data", "metadata bearbeitet_am"],
                                                                    );

                                                                    return Ok(s
                                                                        .unwrap()
                                                                        .geandert_am);
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                Common::Logging::Logger::Log::Dump(
                    "Timestamp file has errors: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    LevelFilter::Error,
                    &[naivedate_timeResult.err().unwrap().to_string().as_str()],
                );
            }
        }

        Err("No patient data available".to_string())
    }
}
