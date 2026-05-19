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
//! This module provides data access utilities for reading and writing SQL queries and statements
//! embedded as assets in the binary.
pub(crate) mod PatientReader;
pub(crate) mod ProcessReader;

use Infrastructure::Datasource::{ QueryType, WriteToDBType };
use welds::WeldsError;
pub(crate) mod SqlScripts {
    use Infrastructure::Datasource::{ QueryType, WriteToDBType };
    use rust_embed::RustEmbed;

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

    fn read_asset<T: RustEmbed>(path: &str) -> Option<String> {
        T::get(path).and_then(|resource| { String::from_utf8(resource.data.into_owned()).ok() })
    }

    // Select ----------------------------
    const QUERY_USERBYID: &str = "userbyid.sql";
    const QUERY_USERBYNAME: &str = "userbyname.sql";
    const QUERY_PATIENTROWCOUNTRESULTDATA: &str = "patientRowCountResultData.sql";
    const QUERY_PATIENTROWRESULTDATA: &str = "patientRowResultData.sql";

    const QUERY_PATIENTRESULTDATA: &str = "patientResultData.sql";
    const QUERY_PATIENTIDENTIFIERRESULTDATA: &str = "patientIdentifierResultData.sql";
    const QUERY_PATIENTIDENTIFIERLISTRESULTDATA: &str = "patientIdentifierListResultData.sql";
    const QUERY_ENUMOPTIONSRESULTDATA: &str = "enumOptionsResultData.sql";
    const QUERY_FIELDOPTIONSRESULTDATA: &str = "fieldOptionsResultData.sql";
    const QUERY_FORMFIELDOPTIONSRESULTDATA: &str = "formFieldOptionsResultData.sql";

    const QUERY_FORMLISTBYPROCESSIDRESULTDATA: &str = "formListByProcessIdResultData.sql";
    const QUERY_FORMLISTBYFORMIDRESULTDATA: &str = "formListByFormIdResultData.sql";
    const QUERY_FIELDLISTRESULTDATA: &str = "fieldListResultData.sql";
    const QUERY_FORMVALUEIDRESULTDATA: &str = "formValueIdResultData.sql";
    const QUERY_FORMVALUEIDBYCHILDFORMIDRESULTDATA: &str = "formValueIdByChildFormIdResultData.sql";
    const QUERY_PROCESSVALUEIDRESULTDATA: &str = "processValueIdResultData.sql";
    const QUERY_FORMIDBYFORMNAMERESULTDATA: &str = "formIdByFormNameResultData.sql";
    const QUERY_FORMIDBYFORMVALUEIDRESULTDATA: &str = "formIdByFormValueIdResultData.sql";
    const QUERY_FORMIDBYPARENTFIELDIDRESULTDATA: &str = "formIdByParentFieldIdResultData.sql";
    const QUERY_FIELDBYFIELDNAMERESULTDATA: &str = "fieldIdByFieldNameResultData.sql";
    const QUERY_FIELDBYFORMFORMVALUERESULTDATA: &str = "fieldIdByFormFormValueResultData.sql";
    const QUERY_FIELDBYCHILDFORMIDRESULTDATA: &str = "fieldIdByChildFormIdResultData.sql";
    const QUERY_PROCESSFORMBYIDRESULTDATA: &str = "processformByIdResultData.sql";
    const QUERY_PROCESSIDBYPROCESSNAMERESULTDATA: &str = "processIdByProcessNameResultData.sql";
    const QUERY_PROCESSVALUEIDBYPATIENTIDRESULTDATA: &str =
        "processValueIdByPatientIdResultData.sql";
    const QUERY_PROCESSVALUEIDBYPATIENTIDANDPROCESSIDRESULTDATA: &str =
        "processValueIdByPatientAndProcessIdResultData.sql";

    const QUERY_PROCESSFIELDSBYFORMRESULTDATA: &str = "processFieldsByFormsResultData.sql";
    const QUERY_FIELDOPTIONSBYFORMIDRESULTDATA: &str = "fieldOptionsByFormIdResultData.sql";

    const QUERY_PROCESSVIEW_PIVOT_TABLE: &str = "processViewPivotTable.sql";
    const QUERY_PROCESSVIEW_PIVOT_COLUMNS: &str = "processViewPivotColumns.sql";
    const QUERY_PROCESSVIEW_PIVOT_TABLE_COUNT: &str = "processViewPivotTableCount.sql";

    const QUERY_ENUMOPTIONRESULTDATA: &str = "enumOptionResultData.sql";
    const QUERY_CHILDFORMVALUERESULTDATA: &str = "childFormValueResultData.sql";
    const QUERY_TEXTVALUERESULTDATA: &str = "textValueResultData.sql";
    const QUERY_NUMBERVALUERESULTDATA: &str = "numberValueResultData.sql";
    const QUERY_DATETIMEVALUERESULTDATA: &str = "datetimeValueResultData.sql";
    const QUERY_BOOLEANVALUERESULTDATA: &str = "booleanValueResultData.sql";

    const QUERY_INITIALCREATEDATBYFORMVALUEIDRESULTDATA: &str =
        "initialCreatedAtByFormValueIdResultData.sql";
    const QUERY_INITIALCREATEDATBYPROCESSVALUEIDRESULTDATA: &str =
        "initialCreatedAtByProcessValueIdResultData.sql";

    // Insert or update ------------------
    const INSERT_USER: &str = "insertuser.sql";
    const UPDATE_USER: &str = "updateuser.sql";
    const INSERT_PATIENT: &str = "insertpatient.sql";
    const UPDATE_PATIENT: &str = "updatepatient.sql";
    const INSERT_PATIENTIDENTIFIER: &str = "insertpatientidentifier.sql";
    const UPDATE_PATIENTIDENTIFIER: &str = "updatepatientidentifier.sql";
    const INSERT_FORM: &str = "insertform.sql";
    const INSERT_PROCESS: &str = "insertprocess.sql";
    const INSERT_FIELD: &str = "insertfield.sql";
    const INSERT_FORMFIELD: &str = "insertformfield.sql";
    const INSERT_ENUMOPTION: &str = "insertenumoption.sql";
    const INSERT_FIELDOPTION: &str = "insertfieldoption.sql";
    const INSERT_PROCESSFORMS: &str = "insertprocessforms.sql";
    const INSERT_FORMFORMFIELDS: &str = "insertformformfields.sql";
    const UPDATE_FORMFORMFIELDS: &str = "updateformformfields.sql";
    const INSERT_PROCESSVALUES: &str = "insertprocessvalues.sql";
    const UPDATE_PROCESSVALUES: &str = "updateprocessvalues.sql";
    const INSERT_FORMVALUES: &str = "insertformvalues.sql";
    const INSERT_FORMVALUESBYID: &str = "insertformvaluesbyid.sql";
    const UPDATE_FORMVALUES: &str = "updateformvalues.sql";
    const INSERT_FORMFORMVALUES: &str = "insertformformvalues.sql";
    const UPDATE_FORMFORMVALUES: &str = "updateformformvalues.sql";

    const INSERT_OR_UPDATE_ENUMVALUE: &str = "enumvalue.sql";
    const DEACTIVATE_ENUMVALUE: &str = "enumvaluedeactivate.sql";

    const INSERT_OR_UPDATE_DATETIMEVALUE: &str = "datetimevalue.sql";
    const DEACTIVATE_DATETIMEVALUE: &str = "datetimevaluedeactivate.sql";

    const INSERT_OR_UPDATE_TEXTVALUE: &str = "textvalue.sql";
    const DEACTIVATE_TEXTVALUE: &str = "textvaluedeactivate.sql";

    const INSERT_OR_UPDATE_NUMBERVALUE: &str = "numbervalue.sql";
    const DEACTIVATE_NUMBERVALUE: &str = "numbervaluedeactivate.sql";

    const INSERT_OR_UPDATE_BOOLEANVALUE: &str = "booleanvalue.sql";
    const DEACTIVATE_BOOLEANVALUE: &str = "booleanvaluedeactivate.sql";

    const INSERT_OR_UPDATE_FORMFIELDOPTIONS: &str = "formfieldoptions.sql";
    const DEACTIVATE_FORMFIELDOPTIONS: &str = "formfieldoptionsdeactivate.sql";

    pub(crate) fn get_query_expression(query_type: QueryType) -> Option<String> {
        match query_type {
            QueryType::Unknown => None,
            QueryType::QueryUserById => { read_asset::<QueryAssets>(QUERY_USERBYID) }
            QueryType::QueryUserByName => { read_asset::<QueryAssets>(QUERY_USERBYNAME) }
            QueryType::QueryPatientRowResultData => {
                read_asset::<QueryAssets>(QUERY_PATIENTROWRESULTDATA)
            }
            QueryType::QueryPatientRowCountResultData => {
                read_asset::<QueryAssets>(QUERY_PATIENTROWCOUNTRESULTDATA)
            }
            QueryType::QueryPatientResultData => {
                read_asset::<QueryAssets>(QUERY_PATIENTRESULTDATA)
            }
            QueryType::QueryPatientIdentifierResultData => {
                read_asset::<QueryAssets>(QUERY_PATIENTIDENTIFIERRESULTDATA)
            }
            QueryType::QueryPatientIdentifierListResultData => {
                read_asset::<QueryAssets>(QUERY_PATIENTIDENTIFIERLISTRESULTDATA)
            }
            QueryType::QueryFormListByProcessIdResultData => {
                read_asset::<QueryAssets>(QUERY_FORMLISTBYPROCESSIDRESULTDATA)
            }
            QueryType::QueryFormListByFormIdResultData => {
                read_asset::<QueryAssets>(QUERY_FORMLISTBYFORMIDRESULTDATA)
            }
            QueryType::QueryFieldListResultData => {
                read_asset::<QueryAssets>(QUERY_FIELDLISTRESULTDATA)
            }
            QueryType::QueryEnumOptionsResultData => {
                read_asset::<QueryAssets>(QUERY_ENUMOPTIONSRESULTDATA)
            }
            QueryType::QueryFieldOptionsResultData => {
                read_asset::<QueryAssets>(QUERY_FIELDOPTIONSRESULTDATA)
            }
            QueryType::QueryFieldOptionsByFormIdResultData => {
                read_asset::<QueryAssets>(QUERY_FIELDOPTIONSBYFORMIDRESULTDATA)
            }
            QueryType::QueryFormFieldOptionsResultData => {
                read_asset::<QueryAssets>(QUERY_FORMFIELDOPTIONSRESULTDATA)
            }
            QueryType::QueryFormIdByFormNameResultData => {
                read_asset::<QueryAssets>(QUERY_FORMIDBYFORMNAMERESULTDATA)
            }
            QueryType::QueryFormIdByFormValueIdResultData => {
                read_asset::<QueryAssets>(QUERY_FORMIDBYFORMVALUEIDRESULTDATA)
            }
            QueryType::QueryFormIdByParentFieldIdResultData => {
                read_asset::<QueryAssets>(QUERY_FORMIDBYPARENTFIELDIDRESULTDATA)
            }
            QueryType::QueryProcessFormByIdResultData => {
                read_asset::<QueryAssets>(QUERY_PROCESSFORMBYIDRESULTDATA)
            }
            QueryType::QueryProcessIdByProcessNameResultData => {
                read_asset::<QueryAssets>(QUERY_PROCESSIDBYPROCESSNAMERESULTDATA)
            }
            QueryType::QueryFieldIdByFieldNameResultData => {
                read_asset::<QueryAssets>(QUERY_FIELDBYFIELDNAMERESULTDATA)
            }
            QueryType::QueryFieldIdByFormFormValueResultData => {
                read_asset::<QueryAssets>(QUERY_FIELDBYFORMFORMVALUERESULTDATA)
            }
            QueryType::QueryFieldIdByChildFormIdResultData => {
                read_asset::<QueryAssets>(QUERY_FIELDBYCHILDFORMIDRESULTDATA)
            }
            QueryType::QueryProcessValueIdResultData => {
                read_asset::<QueryAssets>(QUERY_PROCESSVALUEIDRESULTDATA)
            }
            QueryType::QueryFormValueIdResultData => {
                read_asset::<QueryAssets>(QUERY_FORMVALUEIDRESULTDATA)
            }
            QueryType::QueryFormValueIdByChildFormIdResultData => {
                read_asset::<QueryAssets>(QUERY_FORMVALUEIDBYCHILDFORMIDRESULTDATA)
            }
            QueryType::QueryProcessValueIdByPatientIdResultData => {
                read_asset::<QueryAssets>(QUERY_PROCESSVALUEIDBYPATIENTIDRESULTDATA)
            }
            QueryType::QueryProcessValueIdByPatientIdAndProcessIdResultData => {
                read_asset::<QueryAssets>(QUERY_PROCESSVALUEIDBYPATIENTIDANDPROCESSIDRESULTDATA)
            }
            QueryType::QueryProcessViewPivotTable => {
                read_asset::<QueryAssets>(QUERY_PROCESSVIEW_PIVOT_TABLE)
            }
            QueryType::QueryProcessViewPivotColumns => {
                read_asset::<QueryAssets>(QUERY_PROCESSVIEW_PIVOT_COLUMNS)
            }
            QueryType::QueryProcessViewPivotTableCount => {
                read_asset::<QueryAssets>(QUERY_PROCESSVIEW_PIVOT_TABLE_COUNT)
            }
            QueryType::QueryProcessFieldsByFormResultData => {
                read_asset::<QueryAssets>(QUERY_PROCESSFIELDSBYFORMRESULTDATA)
            }
            QueryType::QueryChildFormValueResultData => {
                read_asset::<QueryValueAssets>(QUERY_CHILDFORMVALUERESULTDATA)
            }
            QueryType::QueryEnumOptionResultData => {
                read_asset::<QueryValueAssets>(QUERY_ENUMOPTIONRESULTDATA)
            }
            QueryType::QueryTextValueResultData => {
                read_asset::<QueryValueAssets>(QUERY_TEXTVALUERESULTDATA)
            }
            QueryType::QueryNumberValueResultData => {
                read_asset::<QueryValueAssets>(QUERY_NUMBERVALUERESULTDATA)
            }
            QueryType::QueryDatetimeValueResultData => {
                read_asset::<QueryValueAssets>(QUERY_DATETIMEVALUERESULTDATA)
            }
            QueryType::QueryBooleanValueResultData => {
                read_asset::<QueryValueAssets>(QUERY_BOOLEANVALUERESULTDATA)
            }
            QueryType::QueryInitialCreatedAtByFormValueIdResultData => {
                read_asset::<QuerySpecialAssets>(QUERY_INITIALCREATEDATBYFORMVALUEIDRESULTDATA)
            }
            QueryType::QueryInitialCreatedAtByProcessValueIdResultData => {
                read_asset::<QuerySpecialAssets>(QUERY_INITIALCREATEDATBYPROCESSVALUEIDRESULTDATA)
            }
        }
    }

    pub(crate) fn get_write_expression(write_type: WriteToDBType) -> Option<String> {
        match write_type {
            WriteToDBType::Unknown => None,
            WriteToDBType::InsertUser => { read_asset::<InsertOrUpdateAssets>(INSERT_USER) }
            WriteToDBType::UpdateUser => { read_asset::<InsertOrUpdateAssets>(UPDATE_USER) }
            WriteToDBType::InsertPatient => { read_asset::<InsertOrUpdateAssets>(INSERT_PATIENT) }
            WriteToDBType::UpdatePatient => { read_asset::<InsertOrUpdateAssets>(UPDATE_PATIENT) }
            WriteToDBType::InsertPatientIdentifier => {
                read_asset::<InsertOrUpdateAssets>(INSERT_PATIENTIDENTIFIER)
            }
            WriteToDBType::UpdatePatientIdentifier => {
                read_asset::<InsertOrUpdateAssets>(UPDATE_PATIENTIDENTIFIER)
            }
            WriteToDBType::InsertForm => { read_asset::<InsertOrUpdateAssets>(INSERT_FORM) }
            WriteToDBType::InsertProcess => { read_asset::<InsertOrUpdateAssets>(INSERT_PROCESS) }
            WriteToDBType::InsertField => { read_asset::<InsertOrUpdateAssets>(INSERT_FIELD) }
            WriteToDBType::InsertFormField => {
                read_asset::<InsertOrUpdateAssets>(INSERT_FORMFIELD)
            }
            WriteToDBType::InsertEnumOption => {
                read_asset::<InsertOrUpdateAssets>(INSERT_ENUMOPTION)
            }
            WriteToDBType::InsertFieldOption => {
                read_asset::<InsertOrUpdateAssets>(INSERT_FIELDOPTION)
            }
            WriteToDBType::InsertProcessForms => {
                read_asset::<InsertOrUpdateAssets>(INSERT_PROCESSFORMS)
            }
            WriteToDBType::InsertFormFormFields => {
                read_asset::<InsertOrUpdateAssets>(INSERT_FORMFORMFIELDS)
            }
            WriteToDBType::UpdateFormFormFields => {
                read_asset::<InsertOrUpdateAssets>(UPDATE_FORMFORMFIELDS)
            }
            WriteToDBType::InsertProcessValues => {
                read_asset::<InsertOrUpdateAssets>(INSERT_PROCESSVALUES)
            }
            WriteToDBType::UpdateProcessValues => {
                read_asset::<InsertOrUpdateAssets>(UPDATE_PROCESSVALUES)
            }
            WriteToDBType::InsertFormValues => {
                read_asset::<InsertOrUpdateAssets>(INSERT_FORMVALUES)
            }
            WriteToDBType::InsertFormValuesById => {
                read_asset::<InsertOrUpdateAssets>(INSERT_FORMVALUESBYID)
            }
            WriteToDBType::UpdateFormValues => {
                read_asset::<InsertOrUpdateAssets>(UPDATE_FORMVALUES)
            }
            WriteToDBType::InsertFormFormValues => {
                read_asset::<InsertOrUpdateAssets>(INSERT_FORMFORMVALUES)
            }
            WriteToDBType::UpdateFormFormValues => {
                read_asset::<InsertOrUpdateAssets>(UPDATE_FORMFORMVALUES)
            }
            WriteToDBType::InsertOrUpdateEnumValue => {
                read_asset::<InsertOrUpdateValueAssets>(INSERT_OR_UPDATE_ENUMVALUE)
            }
            WriteToDBType::InsertOrUpdateDatetimeValue => {
                read_asset::<InsertOrUpdateValueAssets>(INSERT_OR_UPDATE_DATETIMEVALUE)
            }
            WriteToDBType::InsertOrUpdateTextValue => {
                read_asset::<InsertOrUpdateValueAssets>(INSERT_OR_UPDATE_TEXTVALUE)
            }
            WriteToDBType::InsertOrUpdateNumberValue => {
                read_asset::<InsertOrUpdateValueAssets>(INSERT_OR_UPDATE_NUMBERVALUE)
            }
            WriteToDBType::InsertOrUpdateBooleanValue => {
                read_asset::<InsertOrUpdateValueAssets>(INSERT_OR_UPDATE_BOOLEANVALUE)
            }
            WriteToDBType::InsertOrUpdateFormFieldOptions => {
                read_asset::<InsertOrUpdateValueAssets>(INSERT_OR_UPDATE_FORMFIELDOPTIONS)
            }
            WriteToDBType::DeactivateEnumValue => {
                read_asset::<InsertOrUpdateValueAssets>(DEACTIVATE_ENUMVALUE)
            }
            WriteToDBType::DeactivateDatetimeValue => {
                read_asset::<InsertOrUpdateValueAssets>(DEACTIVATE_DATETIMEVALUE)
            }
            WriteToDBType::DeactivateTextValue => {
                read_asset::<InsertOrUpdateValueAssets>(DEACTIVATE_TEXTVALUE)
            }
            WriteToDBType::DeactivateNumberValue => {
                read_asset::<InsertOrUpdateValueAssets>(DEACTIVATE_NUMBERVALUE)
            }
            WriteToDBType::DeactivateBooleanValue => {
                read_asset::<InsertOrUpdateValueAssets>(DEACTIVATE_BOOLEANVALUE)
            }
            WriteToDBType::DeactivateFormFieldOptions => {
                read_asset::<InsertOrUpdateValueAssets>(DEACTIVATE_FORMFIELDOPTIONS)
            }
        }
    }
}

pub(crate) fn get_query_expression(query_type: QueryType) -> Result<String, WeldsError> {
    SqlScripts::get_query_expression(query_type).ok_or_else(|| {
        WeldsError::InsertFailed(format!("- missing query expression for {}", query_type))
    })
}

pub(crate) fn get_write_expression(write_type: WriteToDBType) -> Result<String, WeldsError> {
    SqlScripts::get_write_expression(write_type).ok_or_else(|| {
        WeldsError::InsertFailed(format!("- missing write expression for {}", write_type))
    })
}
