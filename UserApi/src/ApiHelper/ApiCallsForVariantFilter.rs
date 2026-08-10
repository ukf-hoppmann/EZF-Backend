/// Provides API helper functions for variant filter operations with session caching support.
///
/// This module handles communication with the VariantFilter plugin, managing SNV (Single Nucleotide Variant)
/// data loading and caching operations. It includes session-based cache management with key generation,
/// error handling, and compatibility wrappers for REST API contracts.
///
/// # Key Functions
///
/// - `session_cache_key()`: Generates a SHA256-based cache key from a session token
/// - `call_variant_filter()`: Generic plugin request handler with serialization/deserialization
/// - `processLoadSnvData()`: Loads SNV data for specified patients
/// - `processGetSnvCache()`: Retrieves cached SNV data for a session
/// - `process_clear_session_cache()`: Clears SNV cache for a session
/// - `load_snvs()`, `current_session_cache()`, `clear_session_cache()`: Compatibility wrappers
///
/// # Error Handling
///
/// All public functions return `Result` types with `ErrorData` containing user-facing and detailed messages.
/// Internal errors are wrapped with context-specific error messages via `adapter_error()`.
///
/// # Features
///
/// - Base64 URL-safe encoding for cache keys
/// - SHA256 hashing for session tokens
/// - Plugin-based architecture integration
/// - Configuration-driven function mapping
/// - Session and user-scoped request handling
use Entities::{
    Data::{
        ConfigMapper::findValue,
        Error::ErrorData,
        Result::ResultData,
        SnvLoad::{
            ClearSnvCacheRequest,
            GetSnvCacheRequest,
            LoadSnvDataRequest,
            SnvCacheCommand,
            SnvCacheResponse,
            SnvLoadResponse,
        },
    },
    Interfaces::KindOfRepoType,
};
use Infrastructure::MainSetup::MainConfigFactory;
use UseCases::Protocol::VariantFilterFuncton;
use base64::{ engine::general_purpose::URL_SAFE_NO_PAD, Engine };
use serde::{ de::DeserializeOwned, Serialize };
use sha2::{ Digest, Sha256 };
use uuid::Uuid;

const CACHE_CLEANUP_USER: &str = "session-cache-cleanup";

pub fn session_cache_key(session_token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(session_token.as_bytes()))
}

fn adapter_error(user_message: &str, detail: impl Into<String>) -> ErrorData {
    ErrorData {
        userMessage: user_message.to_owned(),
        detailedMessage: Some(detail.into()),
    }
}

fn result_payload(
    response: Box<dyn UseCases::Interfaces::IResponse::IResponse>
) -> Result<String, ErrorData> {
    if !response.hasRepository() {
        return Err(
            adapter_error("VariantFilter returned no result", "plugin response has no repository")
        );
    }

    let repository = response.getRepository();
    let encoded = repository
        .to_json(true)
        .map_err(|error| {
            adapter_error("VariantFilter result could not be read", error.to_string())
        })?;

    if repository.getType() == KindOfRepoType::ERRORREPO {
        return Err(
            serde_json
                ::from_str::<ErrorData>(&encoded)
                .unwrap_or_else(|error| {
                    adapter_error(
                        "VariantFilter returned an invalid error response",
                        error.to_string()
                    )
                })
        );
    }

    serde_json
        ::from_str::<ResultData>(&encoded)
        .map(|result| result.result)
        .map_err(|error| {
            adapter_error("VariantFilter returned an invalid result response", error.to_string())
        })
}

fn call_variant_filter<T, R>(
    user_id: &str,
    function: VariantFilterFuncton,
    request: &T
)
    -> Result<R, ErrorData>
    where T: Serialize + ?Sized, R: DeserializeOwned
{
    let function_name = function.to_string();
    let main_config = MainConfigFactory::get_config();
    let plugin_name = findValue(&function_name, &main_config.function_modules).ok_or_else(|| {
        ErrorData {
            userMessage: "Function not configured - contact system administrator please".to_owned(),
            detailedMessage: Some(format!("Related function is '{function_name}'")),
        }
    })?;
    let params = serde_json
        ::to_string(request)
        .map_err(|error| {
            adapter_error("VariantFilter request could not be created", error.to_string())
        })?;
    let response = UseCases::Plugin::Factory
        ::apply_plugin_request_scoped(user_id, &plugin_name, None, &function_name, &params)
        .map_err(|error| { adapter_error("VariantFilter operation failed", error.to_string()) })?;
    let payload = result_payload(response)?;

    serde_json
        ::from_str::<R>(&payload)
        .map_err(|error| {
            adapter_error("VariantFilter result has an unexpected format", error.to_string())
        })
}

pub fn processLoadSnvData(
    session_key: &str,
    user_id: &str,
    patient_ids: &[Uuid]
) -> Result<SnvLoadResponse, ErrorData> {
    call_variant_filter(
        user_id,
        VariantFilterFuncton::LoadSnvData,
        &(LoadSnvDataRequest {
            session_key: session_key.to_owned(),
            user_id: user_id.to_owned(),
            patient_ids: patient_ids.to_vec(),
        })
    )
}

pub fn processGetSnvCache(
    session_key: &str,
    user_id: &str
) -> Result<Option<SnvCacheResponse>, ErrorData> {
    call_variant_filter(
        user_id,
        VariantFilterFuncton::GetSnvCache,
        &SnvCacheCommand::Get(GetSnvCacheRequest {
            session_key: session_key.to_owned(),
            user_id: user_id.to_owned(),
        })
    )
}

fn process_clear_session_cache(session_key: &str) -> Result<(), ErrorData> {
    let _: serde_json::Value = call_variant_filter(
        CACHE_CLEANUP_USER,
        VariantFilterFuncton::GetSnvCache,
        &SnvCacheCommand::Clear(ClearSnvCacheRequest {
            session_key: session_key.to_owned(),
        })
    )?;
    Ok(())
}

/// Compatibility wrapper retaining the former REST-helper contract.
pub fn load_snvs(
    session_key: &str,
    user_id: &str,
    patient_ids: &[Uuid]
) -> Result<SnvLoadResponse, String> {
    processLoadSnvData(session_key, user_id, patient_ids).map_err(error_message)
}

/// Compatibility wrapper retaining the former cache-read contract.
pub fn current_session_cache(
    session_key: &str,
    user_id: &str
) -> Result<Option<SnvCacheResponse>, String> {
    processGetSnvCache(session_key, user_id).map_err(error_message)
}

pub fn clear_session_cache(session_key: &str) -> Result<(), String> {
    process_clear_session_cache(session_key).map_err(error_message)
}

pub fn clear_session_cache_for_token(session_token: &str) -> Result<(), String> {
    clear_session_cache(&session_cache_key(session_token))
}

pub fn error_message(error: ErrorData) -> String {
    error.detailedMessage.unwrap_or(error.userMessage)
}
