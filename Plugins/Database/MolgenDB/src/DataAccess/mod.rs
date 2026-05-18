//! This module provides data access utilities for reading and writing SQL queries and statements
//! embedded as assets in the binary. It exposes functions to retrieve SQL expressions for various
//! query and write operations, based on the provided `QueryType` or `WriteToDBType` enums.
//!
//! # Modules
//! - `PatientReader`: Functionality for reading patient data.
//! - `ProcessReader`: Functionality for reading process data.
//! - `SqlScripts`: Embeds SQL scripts as assets and provides functions to retrieve them.
//!
//! # Functions
//! - `get_query_expression(query_type: QueryType) -> Result<String, WeldsError>`:
//!   Retrieves the SQL query string for the given `QueryType`. Returns an error if the query is missing.
//!
//! - `get_write_expression(write_type: WriteToDBType) -> Result<String, WeldsError>`:
//!   Retrieves the SQL write statement for the given `WriteToDBType`. Returns an error if the statement is missing.
//!
//! # Details
//! The module uses the `rust-embed` crate to embed SQL files from the `sqlscripts/` directory at compile time.
//! The `SqlScripts` submodule contains constants for each SQL file and functions to retrieve their contents as strings.
//!
//! # Errors
//! If a requested SQL script is missing, the functions return a `WeldsError::InsertFailed` with a descriptive message.
//!
//! # Usage
//! ```rust
//! use crate::DataAccess::{get_query_expression, get_write_expression};
//! use Infrastructure::Datasource::{QueryType, WriteToDBType};
//!
//! let query = get_query_expression(QueryType::QueryUserById)?;
//! let write = get_write_expression(WriteToDBType::InsertUser)?;
//! ```
pub(crate) mod PatientReader;
pub(crate) mod ProcessReader;

use Infrastructure::Datasource::{ QueryType, WriteToDBType };
use welds::WeldsError;
use crate::DataAccess::SqlScripts::{ GetQueryExpression, GetWriteExpression };
pub(crate) mod SqlScripts {
    use rust_embed::RustEmbed;
    use Infrastructure::Datasource::{ QueryType, WriteToDBType };
    #[derive(RustEmbed)]
    #[folder = "sqlscripts/read/"]
    struct QueryAssets;

    #[derive(RustEmbed)]
    #[folder = "sqlscripts/read/specials/"]
    struct QuerySpecialAssets;

    #[derive(RustEmbed)]
    #[folder = "sqlscripts/read/values/"]
    struct QueryValueAssets;
    #[derive(RustEmbed)]
    #[folder = "sqlscripts/write/"]
    struct InsertOrUpdateAssets;

    #[derive(RustEmbed)]
    #[folder = "sqlscripts/write/values/"]
    struct InsertOrUpdateValueAssets;

    // Select ----------------------------
    const QUERY_USERBYID: &'static str = "userbyid.sql";
    const QUERY_USERBYNAME: &'static str = "userbyname.sql";
    const QUERY_PATIENTROWCOUNTRESULTDATA: &'static str = "patientRowCountResultData.sql";
    const QUERY_PATIENTROWRESULTDATA: &'static str = "patientRowResultData.sql";

    const QUERY_PATIENTRESULTDATA: &'static str = "patientResultData.sql";
    const QUERY_PATIENTIDENTIFIERRESULTDATA: &'static str = "patientIdentifierResultData.sql";
    const QUERY_PATIENTIDENTIFIERLISTRESULTDATA: &'static str =
        "patientIdentifierListResultData.sql";
    const QUERY_ENUMOPTIONSRESULTDATA: &'static str = "enumOptionsResultData.sql";
    const QUERY_FIELDOPTIONSRESULTDATA: &'static str = "fieldOptionsResultData.sql";

    const QUERY_FORMLISTBYPROCESSIDRESULTDATA: &'static str = "formListByProcessIdResultData.sql";
    const QUERY_FORMLISTBYFORMIDRESULTDATA: &'static str = "formListByFormIdResultData.sql";
    const QUERY_FIELDLISTRESULTDATA: &'static str = "fieldListResultData.sql";
    const QUERY_FORMVALUEIDRESULTDATA: &'static str = "formValueIdResultData.sql";
    const QUERY_FORMVALUEIDBYCHILDFORMIDRESULTDATA: &'static str =
        "formValueIdByChildFormIdResultData.sql";
    const QUERY_PROCESSVALUEIDRESULTDATA: &'static str = "processValueIdResultData.sql";
    const QUERY_FORMIDBYFORMNAMERESULTDATA: &'static str = "formIdByFormNameResultData.sql";
    const QUERY_FORMIDBYFORMVALUEIDRESULTDATA: &'static str = "formIdByFormValueIdResultData.sql";
    const QUERY_FORMIDBYPARENTFIELDIDRESULTDATA: &'static str =
        "formIdByParentFieldIdResultData.sql";
    const QUERY_FIELDBYFIELDNAMERESULTDATA: &'static str = "fieldIdByFieldNameResultData.sql";
    const QUERY_FIELDBYFORMFORMVALUERESULTDATA: &'static str =
        "fieldIdByFormFormValueResultData.sql";
    const QUERY_FIELDBYCHILDFORMIDRESULTDATA: &'static str = "fieldIdByChildFormIdResultData.sql";
    const QUERY_PROCESSFORMBYIDRESULTDATA: &'static str = "processformByIdResultData.sql";
    const QUERY_PROCESSIDBYPROCESSNAMERESULTDATA: &'static str =
        "processIdByProcessNameResultData.sql";
    const QUERY_PROCESSVALUEIDBYPATIENTIDRESULTDATA: &'static str =
        "processValueIdByPatientIdResultData.sql";
    const QUERY_PROCESSVALUEIDBYPATIENTIDANDPROCESSIDRESULTDATA: &'static str =
        "processValueIdByPatientAndProcessIdResultData.sql";

    const QUERY_PROCESSFIELDSBYFORMRESULTDATA: &'static str = "processFieldsByFormsResultData.sql";

    const QUERY_FIELDOPTIONSBYFORMIDRESULTDATA: &'static str = "fieldOptionsByFormIdResultData.sql";

    // new filter queries for new db views
    //**************************************
    const QUERY_PROCESSVIEW_PIVOT_TABLE: &'static str = "processViewPivotTable.sql";
    const QUERY_PROCESSVIEW_PIVOT_COLUMNS: &'static str = "processViewPivotColumns.sql";
    const QUERY_PROCESSVIEW_PIVOT_TABLE_COUNT: &'static str = "processViewPivotTableCount.sql";
    //**************************************

    const QUERY_ENUMOPTIONRESULTDATA: &'static str = "enumOptionResultData.sql";
    const QUERY_CHILDFORMVALUERESULTDATA: &'static str = "childFormValueResultData.sql";
    const QUERY_TEXTVALUERESULTDATA: &'static str = "textValueResultData.sql";
    const QUERY_NUMBERVALUERESULTDATA: &'static str = "numberValueResultData.sql";
    const QUERY_DATETIMEVALUERESULTDATA: &'static str = "datetimeValueResultData.sql";
    const QUERY_BOOLEANVALUERESULTDATA: &'static str = "booleanValueResultData.sql";

    const QUERY_INITIALCREATEDATBYFORMVALUEIDRESULTDATA: &'static str =
        "initialCreatedAtByFormValueIdResultData.sql";
    const QUERY_INITIALCREATEDATBYPROCESSVALUEIDRESULTDATA: &'static str =
        "initialCreatedAtByProcessValueIdResultData.sql";

    // Insert or update ------------------
    const INSERT_USER: &'static str = "insertuser.sql";
    const UPDATE_USER: &'static str = "updateuser.sql";
    const INSERT_PATIENT: &'static str = "insertpatient.sql";
    const UPDATE_PATIENT: &'static str = "updatepatient.sql";
    const INSERT_PATIENTIDENTIFIER: &'static str = "insertpatientidentifier.sql";
    const UPDATE_PATIENTIDENTIFIER: &'static str = "updatepatientidentifier.sql";
    const INSERT_FORM: &'static str = "insertform.sql";
    const INSERT_PROCESS: &'static str = "insertprocess.sql";
    const INSERT_FIELD: &'static str = "insertfield.sql";
    const INSERT_FORMFIELD: &'static str = "insertformfield.sql";
    const INSERT_ENUMOPTION: &'static str = "insertenumoption.sql";
    const INSERT_FIELDOPTION: &'static str = "insertfieldoption.sql";
    //const INSERT_FIELDOPTIONVALUE: &'static str = "fieldoptionvalue.sql";
    const INSERT_PROCESSFORMS: &'static str = "insertprocessforms.sql";
    const INSERT_FORMFORMFIELDS: &'static str = "insertformformfields.sql";
    const UPDATE_FORMFORMFIELDS: &'static str = "updateformformfields.sql";
    const INSERT_PROCESSVALUES: &'static str = "insertprocessvalues.sql";
    const UPDATE_PROCESSVALUES: &'static str = "updateprocessvalues.sql";
    const INSERT_FORMVALUES: &'static str = "insertformvalues.sql";
    const INSERT_FORMVALUESBYID: &'static str = "insertformvaluesbyid.sql";
    const UPDATE_FORMVALUES: &'static str = "updateformvalues.sql";
    const INSERT_FORMFORMVALUES: &'static str = "insertformformvalues.sql";
    const UPDATE_FORMFORMVALUES: &'static str = "updateformformvalues.sql";

    const INSERT_OR_UPDATE_ENUMVALUE: &'static str = "enumvalue.sql";
    const DEACTIVATE_ENUMVALUE: &'static str = "enumvaluedeactivate.sql";

    const INSERT_OR_UPDATE_DATETIMEVALUE: &'static str = "datetimevalue.sql";
    const DEACTIVATE_DATETIMEVALUE: &'static str = "datetimevaluedeactivate.sql";

    const INSERT_OR_UPDATE_TEXTVALUE: &'static str = "textvalue.sql";
    const DEACTIVATE_TEXTVALUE: &'static str = "textvaluedeactivate.sql";

    const INSERT_OR_UPDATE_NUMBERVALUE: &'static str = "numbervalue.sql";
    const DEACTIVATE_NUMBERVALUE: &'static str = "numbervaluedeactivate.sql";

    const INSERT_OR_UPDATE_BOOLEANVALUE: &'static str = "booleanvalue.sql";
    const DEACTIVATE_BOOLEANVALUE: &'static str = "booleanvaluedeactivate.sql";

    const INSERT_OR_UPDATE_FORMFIELDOPTIONS: &'static str = "formfieldoptions.sql";
    const DEACTIVATE_FORMFIELDOPTIONS: &'static str = "formfieldoptionsdeactivate.sql";
    const QUERY_FORMFIELDOPTIONSRESULTDATA: &'static str = "formfieldOptionsResultData.sql";

    pub(crate) fn GetQueryExpression(query: &str) -> Option<String> {
        let test = query.parse::<QueryType>();
        if let Ok(query) = test {
            match query {
                QueryType::QueryUserById => {
                    let ref resourceOption = QueryAssets::get(QUERY_USERBYID);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryUserByName => {
                    let ref resourceOption = QueryAssets::get(QUERY_USERBYNAME);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryPatientRowResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_PATIENTROWRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryPatientRowCountResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_PATIENTROWCOUNTRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryPatientResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_PATIENTRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryPatientIdentifierResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_PATIENTIDENTIFIERRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryPatientIdentifierListResultData => {
                    let ref resourceOption = QueryAssets::get(
                        QUERY_PATIENTIDENTIFIERLISTRESULTDATA
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFormListByProcessIdResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FORMLISTBYPROCESSIDRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFormListByFormIdResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FORMLISTBYFORMIDRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFieldListResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FIELDLISTRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryEnumOptionsResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_ENUMOPTIONSRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFieldOptionsResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FIELDOPTIONSRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFieldOptionsByFormIdResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FIELDOPTIONSBYFORMIDRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFormFieldOptionsResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FORMFIELDOPTIONSRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFormIdByFormNameResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FORMIDBYFORMNAMERESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFormIdByFormValueIdResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FORMIDBYFORMVALUEIDRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFormIdByParentFieldIdResultData => {
                    let ref resourceOption = QueryAssets::get(
                        QUERY_FORMIDBYPARENTFIELDIDRESULTDATA
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryProcessFormByIdResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_PROCESSFORMBYIDRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryProcessIdByProcessNameResultData => {
                    let ref resourceOption = QueryAssets::get(
                        QUERY_PROCESSIDBYPROCESSNAMERESULTDATA
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFieldIdByFieldNameResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FIELDBYFIELDNAMERESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFieldIdByFormFormValueResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FIELDBYFORMFORMVALUERESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFieldIdByChildFormIdResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FIELDBYCHILDFORMIDRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryProcessValueIdResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_PROCESSVALUEIDRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFormValueIdResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FORMVALUEIDRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFormValueIdByChildFormIdResultData => {
                    let ref resourceOption = QueryAssets::get(
                        QUERY_FORMVALUEIDBYCHILDFORMIDRESULTDATA
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryProcessValueIdByPatientIdResultData => {
                    let ref resourceOption = QueryAssets::get(
                        QUERY_PROCESSVALUEIDBYPATIENTIDRESULTDATA
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }

                QueryType::QueryProcessValueIdByPatientIdAndProcessIdResultData => {
                    let ref resourceOption = QueryAssets::get(
                        QUERY_PROCESSVALUEIDBYPATIENTIDANDPROCESSIDRESULTDATA
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryProcessViewPivotTable => {
                    let ref resourceOption = QueryAssets::get(QUERY_PROCESSVIEW_PIVOT_TABLE);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryProcessViewPivotColumns => {
                    let ref resourceOption = QueryAssets::get(QUERY_PROCESSVIEW_PIVOT_COLUMNS);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryProcessViewPivotTableCount => {
                    let ref resourceOption = QueryAssets::get(QUERY_PROCESSVIEW_PIVOT_TABLE_COUNT);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryProcessFieldsByFormResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_PROCESSFIELDSBYFORMRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryChildFormValueResultData => {
                    let ref resourceOption = QueryValueAssets::get(QUERY_CHILDFORMVALUERESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryEnumOptionResultData => {
                    let ref resourceOption = QueryValueAssets::get(QUERY_ENUMOPTIONRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryTextValueResultData => {
                    let ref resourceOption = QueryValueAssets::get(QUERY_TEXTVALUERESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryNumberValueResultData => {
                    let ref resourceOption = QueryValueAssets::get(QUERY_NUMBERVALUERESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryDatetimeValueResultData => {
                    let ref resourceOption = QueryValueAssets::get(QUERY_DATETIMEVALUERESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryBooleanValueResultData => {
                    let ref resourceOption = QueryValueAssets::get(QUERY_BOOLEANVALUERESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                // Initial created at queries for form and process value ids
                QueryType::QueryInitialCreatedAtByFormValueIdResultData => {
                    let ref resourceOption = QuerySpecialAssets::get(
                        QUERY_INITIALCREATEDATBYFORMVALUEIDRESULTDATA
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryInitialCreatedAtByProcessValueIdResultData => {
                    let ref resourceOption = QuerySpecialAssets::get(
                        QUERY_INITIALCREATEDATBYPROCESSVALUEIDRESULTDATA
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                _ => unreachable!(),
            }
        }

        None
    }

    pub(crate) fn GetWriteExpression(writer: &str) -> Option<String> {
        let test = writer.parse::<WriteToDBType>();
        if let Ok(writeType) = test {
            match writeType {
                WriteToDBType::InsertUser => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_USER);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::UpdateUser => {
                    let ref resourceOption = InsertOrUpdateAssets::get(UPDATE_USER);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertPatient => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_PATIENT);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::UpdatePatient => {
                    let ref resourceOption = InsertOrUpdateAssets::get(UPDATE_PATIENT);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertPatientIdentifier => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_PATIENTIDENTIFIER);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::UpdatePatientIdentifier => {
                    let ref resourceOption = InsertOrUpdateAssets::get(UPDATE_PATIENTIDENTIFIER);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertForm => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_FORM);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertProcess => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_PROCESS);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertField => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_FIELD);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertFormField => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_FORMFIELD);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertEnumOption => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_ENUMOPTION);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertFieldOption => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_FIELDOPTION);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                // WriteToDBType::InsertFieldOptionValue => {
                //     let ref resourceOption = InsertOrUpdateAssets::get(INSERT_FIELDOPTIONVALUE);
                //     if let Some(resource) = resourceOption.as_ref() {
                //         let expression = std::str
                //             ::from_utf8(resource.data.as_ref())
                //             .unwrap()
                //             .to_string();
                //         return Some(expression);
                //     }
                // }
                WriteToDBType::InsertProcessForms => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_PROCESSFORMS);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertFormFormFields => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_FORMFORMFIELDS);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::UpdateFormFormFields => {
                    let ref resourceOption = InsertOrUpdateAssets::get(UPDATE_FORMFORMFIELDS);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertProcessValues => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_PROCESSVALUES);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::UpdateProcessValues => {
                    let ref resourceOption = InsertOrUpdateAssets::get(UPDATE_PROCESSVALUES);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertFormValues => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_FORMVALUES);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertFormValuesById => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_FORMVALUESBYID);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::UpdateFormValues => {
                    let ref resourceOption = InsertOrUpdateAssets::get(UPDATE_FORMVALUES);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertFormFormValues => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_FORMFORMVALUES);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::UpdateFormFormValues => {
                    let ref resourceOption = InsertOrUpdateAssets::get(UPDATE_FORMFORMVALUES);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertOrUpdateEnumValue => {
                    let ref resourceOption = InsertOrUpdateValueAssets::get(
                        INSERT_OR_UPDATE_ENUMVALUE
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertOrUpdateDatetimeValue => {
                    let ref resourceOption = InsertOrUpdateValueAssets::get(
                        INSERT_OR_UPDATE_DATETIMEVALUE
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertOrUpdateTextValue => {
                    let ref resourceOption = InsertOrUpdateValueAssets::get(
                        INSERT_OR_UPDATE_TEXTVALUE
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertOrUpdateNumberValue => {
                    let ref resourceOption = InsertOrUpdateValueAssets::get(
                        INSERT_OR_UPDATE_NUMBERVALUE
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertOrUpdateBooleanValue => {
                    let ref resourceOption = InsertOrUpdateValueAssets::get(
                        INSERT_OR_UPDATE_BOOLEANVALUE
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::InsertOrUpdateFormFieldOptions => {
                    let ref resourceOption = InsertOrUpdateValueAssets::get(
                        INSERT_OR_UPDATE_FORMFIELDOPTIONS
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::DeactivateEnumValue => {
                    let ref resourceOption = InsertOrUpdateValueAssets::get(DEACTIVATE_ENUMVALUE);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::DeactivateDatetimeValue => {
                    let ref resourceOption =
                        InsertOrUpdateValueAssets::get(DEACTIVATE_DATETIMEVALUE);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::DeactivateTextValue => {
                    let ref resourceOption = InsertOrUpdateValueAssets::get(DEACTIVATE_TEXTVALUE);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::DeactivateNumberValue => {
                    let ref resourceOption = InsertOrUpdateValueAssets::get(DEACTIVATE_NUMBERVALUE);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::DeactivateBooleanValue => {
                    let ref resourceOption =
                        InsertOrUpdateValueAssets::get(DEACTIVATE_BOOLEANVALUE);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                WriteToDBType::DeactivateFormFieldOptions => {
                    let ref resourceOption = InsertOrUpdateValueAssets::get(
                        DEACTIVATE_FORMFIELDOPTIONS
                    );
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str
                            ::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                _ => unreachable!(),
            }
        }

        None
    }
}

pub(crate) fn get_query_expression(query_type: QueryType) -> Result<String, WeldsError> {
    GetQueryExpression(&query_type.to_string()).ok_or_else(|| {
        WeldsError::InsertFailed(format!("- missing query expression for {}", query_type))
    })
}

pub(crate) fn get_write_expression(write_type: WriteToDBType) -> Result<String, WeldsError> {
    GetWriteExpression(&write_type.to_string()).ok_or_else(|| {
        WeldsError::InsertFailed(format!("- missing write expression for {}", write_type))
    })
}
