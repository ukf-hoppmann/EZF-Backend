#include "ezf_plugin_abi_v2.h"

#include <algorithm>
#include <cctype>
#include <cstdlib>
#include <cstring>
#include <new>
#include <string>
#include <string_view>
#include <utility>

namespace
{
    using namespace ezf::plugin_abi;

    constexpr char kPluginName[] = "Cpp23AbiSmokeTest";
    constexpr char kEndpointId[] = "cpp23-abi-ping";
    constexpr char kEndpointPath[] = "/cpp23-abi-smoke/ping";

    static_assert(kPluginContractVersion == 11,
                  "Keep contract_version in manifest_json() synchronized with the ABI mirror.");

    struct PluginContext
    {
        bool loaded{true};
    };

    bool cancelled(PluginCancellationV2 cancellation) noexcept
    {
        return cancellation.is_cancelled != nullptr &&
               cancellation.is_cancelled(cancellation.context);
    }

    bool write_buffer(AbiBuffer *out, std::string_view text) noexcept
    {
        if (out == nullptr || text.size() > kMaxAbiBufferBytes)
        {
            return false;
        }
        *out = AbiBuffer{nullptr, 0, 0};
        if (text.empty())
        {
            return true;
        }
        auto *ptr = static_cast<std::uint8_t *>(std::malloc(text.size()));
        if (ptr == nullptr)
        {
            return false;
        }
        std::memcpy(ptr, text.data(), text.size());
        *out = AbiBuffer{ptr, text.size(), text.size()};
        return true;
    }

    std::string json_quote(std::string_view input)
    {
        std::string out;
        out.reserve(input.size() + 2);
        out.push_back('"');
        constexpr char hex[] = "0123456789abcdef";
        for (const unsigned char c : input)
        {
            switch (c)
            {
            case '"':
                out += "\\\"";
                break;
            case '\\':
                out += "\\\\";
                break;
            case '\b':
                out += "\\b";
                break;
            case '\f':
                out += "\\f";
                break;
            case '\n':
                out += "\\n";
                break;
            case '\r':
                out += "\\r";
                break;
            case '\t':
                out += "\\t";
                break;
            default:
                if (c < 0x20)
                {
                    out += "\\u00";
                    out.push_back(hex[(c >> 4) & 0x0f]);
                    out.push_back(hex[c & 0x0f]);
                }
                else
                {
                    out.push_back(static_cast<char>(c));
                }
            }
        }
        out.push_back('"');
        return out;
    }

    // A tiny top-level JSON field reader for the three ASCII-valued fields used by this smoke
    // endpoint. It skips nested values and string contents, so text inside raw_query/body cannot be
    // mistaken for a top-level property. It intentionally avoids adding a third-party JSON dependency.
    void skip_ws(std::string_view json, std::size_t &pos)
    {
        while (pos < json.size() && std::isspace(static_cast<unsigned char>(json[pos])))
            ++pos;
    }

    bool parse_json_string(std::string_view json, std::size_t &pos, std::string *output)
    {
        if (pos >= json.size() || json[pos] != '"')
            return false;
        ++pos;
        if (output != nullptr)
            output->clear();
        while (pos < json.size())
        {
            const unsigned char c = static_cast<unsigned char>(json[pos++]);
            if (c == '"')
                return true;
            if (c < 0x20)
                return false;
            if (c != '\\')
            {
                if (output != nullptr)
                    output->push_back(static_cast<char>(c));
                continue;
            }
            if (pos >= json.size())
                return false;
            const char escaped = json[pos++];
            char decoded = '\0';
            switch (escaped)
            {
            case '"':
                decoded = '"';
                break;
            case '\\':
                decoded = '\\';
                break;
            case '/':
                decoded = '/';
                break;
            case 'b':
                decoded = '\b';
                break;
            case 'f':
                decoded = '\f';
                break;
            case 'n':
                decoded = '\n';
                break;
            case 'r':
                decoded = '\r';
                break;
            case 't':
                decoded = '\t';
                break;
            case 'u':
                // Consume the four hex digits. The endpoint id/method/path are ASCII by contract;
                // a Unicode-escaped value is represented by '?' and therefore won't match.
                if (pos + 4 > json.size())
                    return false;
                for (std::size_t i = 0; i < 4; ++i)
                {
                    if (!std::isxdigit(static_cast<unsigned char>(json[pos + i])))
                        return false;
                }
                pos += 4;
                decoded = '?';
                break;
            default:
                return false;
            }
            if (output != nullptr)
                output->push_back(decoded);
        }
        return false;
    }

    bool skip_json_value(std::string_view json, std::size_t &pos)
    {
        skip_ws(json, pos);
        if (pos >= json.size())
            return false;
        if (json[pos] == '"')
            return parse_json_string(json, pos, nullptr);
        if (json[pos] == '{' || json[pos] == '[')
        {
            std::size_t depth = 0;
            bool in_string = false;
            bool escaped = false;
            for (; pos < json.size(); ++pos)
            {
                const char c = json[pos];
                if (in_string)
                {
                    if (escaped)
                        escaped = false;
                    else if (c == '\\')
                        escaped = true;
                    else if (c == '"')
                        in_string = false;
                    continue;
                }
                if (c == '"')
                    in_string = true;
                else if (c == '{' || c == '[')
                    ++depth;
                else if (c == '}' || c == ']')
                {
                    if (depth == 0)
                        return false;
                    --depth;
                    if (depth == 0)
                    {
                        ++pos;
                        return true;
                    }
                }
            }
            return false;
        }
        const std::size_t start = pos;
        while (pos < json.size() && json[pos] != ',' && json[pos] != '}' &&
               json[pos] != ']' && !std::isspace(static_cast<unsigned char>(json[pos])))
        {
            ++pos;
        }
        return pos > start;
    }

    bool json_string_field(std::string_view json, std::string_view field, std::string &value)
    {
        std::size_t pos = 0;
        skip_ws(json, pos);
        if (pos >= json.size() || json[pos++] != '{')
            return false;
        while (pos < json.size())
        {
            skip_ws(json, pos);
            if (pos < json.size() && json[pos] == '}')
                return false;

            std::string key;
            if (!parse_json_string(json, pos, &key))
                return false;
            skip_ws(json, pos);
            if (pos >= json.size() || json[pos++] != ':')
                return false;
            skip_ws(json, pos);

            if (key == field)
                return parse_json_string(json, pos, &value);
            if (!skip_json_value(json, pos))
                return false;
            skip_ws(json, pos);
            if (pos < json.size() && json[pos] == ',')
            {
                ++pos;
                continue;
            }
            return false;
        }
        return false;
    }

    std::string endpoint_success_envelope(std::string_view body)
    {
        // Legacy V2 wire shape: Result<PluginEndpointResponse, PluginEndpointError> with body
        // represented as a UTF-8 JSON string by PluginContracts' body serde adapter.
        return std::string("{\"Ok\":{\"status\":200,\"content_type\":\"application/json\",\"headers\":[],\"body\":") +
               json_quote(body) + "}}";
    }

    std::string endpoint_success_metadata()
    {
        // ABI V2 raw-response extension: metadata carries no response body. The raw body is returned
        // through body_out and merged by the Rust host after metadata validation.
        return R"json({"Ok":{"status":200,"content_type":"application/json","headers":[],"body":""}})json";
    }

    const std::string_view kPingBody =
        R"json({"plugin":"Cpp23AbiSmokeTest","language":"C++23","abi_version":2,"endpoint":"ping","loaded":true,"message":"C++ plugin crossed Rust PluginHost ABI successfully"})json";

    std::string endpoint_error_envelope(std::uint16_t status, std::string_view code,
                                        std::string_view user_message, std::string_view details)
    {
        return std::string("{\"Err\":{\"status\":") + std::to_string(status) +
               ",\"code\":" + json_quote(code) +
               ",\"user_message\":" + json_quote(user_message) +
               ",\"detailed_message\":" + json_quote(details) + "}}";
    }

    std::string_view manifest_json()
    {
        // contract_version must match PluginContracts::ApiContract::PLUGIN_CONTRACT_VERSION.
        return R"json({
"contract_version":11,
"name":"Cpp23AbiSmokeTest",
"version":"0.1.0",
"kind":"Domain",
"endpoints":[{
"id":"cpp23-abi-ping",
"method":"Get",
"path":"/cpp23-abi-smoke/ping",
"authorization":"authenticated_only",
"consumes":null,
"produces":"application/json",
"max_body_bytes":null,
"query_parameters":[],
"tag":"C++23 ABI Smoke Test",
"summary":"C++23 plugin ABI ping",
"description":"Minimal endpoint used to verify that the Rust PluginHost can load and invoke a C++23 shared library through Plugin ABI V2."
}]
})json";
    }

    std::int32_t EZF_PLUGIN_CALL plugin_name(void *context, PluginCancellationV2 cancellation,
                                             AbiBuffer *response_out) noexcept
    {
        if (context == nullptr || response_out == nullptr)
            return kStatusInvalidArgument;
        if (cancelled(cancellation))
            return kStatusCancelled;
        return write_buffer(response_out, json_quote(kPluginName)) ? kStatusOk : kStatusSerialization;
    }

    std::int32_t EZF_PLUGIN_CALL plugin_manifest(void *context, PluginCancellationV2 cancellation,
                                                 AbiBuffer *response_out) noexcept
    {
        if (context == nullptr || response_out == nullptr)
            return kStatusInvalidArgument;
        if (cancelled(cancellation))
            return kStatusCancelled;
        return write_buffer(response_out, manifest_json()) ? kStatusOk : kStatusSerialization;
    }

    std::int32_t EZF_PLUGIN_CALL plugin_on_load(void *context, PluginCancellationV2 cancellation) noexcept
    {
        if (context == nullptr)
            return kStatusInvalidArgument;
        if (cancelled(cancellation))
            return kStatusCancelled;
        static_cast<PluginContext *>(context)->loaded = true;
        return kStatusOk;
    }

    std::int32_t EZF_PLUGIN_CALL plugin_is_loaded(void *context, PluginCancellationV2 cancellation) noexcept
    {
        if (context == nullptr)
            return kStatusInvalidArgument;
        if (cancelled(cancellation))
            return kStatusCancelled;
        return static_cast<PluginContext *>(context)->loaded ? kStatusOk : kStatusNotInitialized;
    }

    std::int32_t EZF_PLUGIN_CALL plugin_handle_endpoint(void *context, AbiSlice request,
                                                        PluginCancellationV2 cancellation,
                                                        AbiBuffer *response_out) noexcept
    {
        if (context == nullptr || response_out == nullptr ||
            (request.len == 0 || request.ptr == nullptr) || request.len > kMaxAbiBufferBytes)
        {
            return kStatusInvalidArgument;
        }
        *response_out = AbiBuffer{nullptr, 0, 0};
        if (cancelled(cancellation))
            return kStatusCancelled;

        const auto *plugin = static_cast<PluginContext *>(context);
        if (!plugin->loaded)
            return kStatusNotInitialized;

        try
        {
            const std::string_view request_json(
                reinterpret_cast<const char *>(request.ptr), request.len);
            std::string endpoint_id;
            std::string method;
            std::string raw_path;
            if (!json_string_field(request_json, "endpoint_id", endpoint_id) ||
                !json_string_field(request_json, "method", method) ||
                !json_string_field(request_json, "raw_path", raw_path))
            {
                return kStatusSerialization;
            }

            std::string envelope;
            if (endpoint_id == kEndpointId && method == "Get" && raw_path == kEndpointPath)
            {
                envelope = endpoint_success_envelope(kPingBody);
            }
            else
            {
                const std::string detail = "Unknown or unsupported endpoint: " + endpoint_id;
                envelope = endpoint_error_envelope(404, "plugin_endpoint_not_supported",
                                                   "The plugin endpoint is not supported", detail);
            }
            return write_buffer(response_out, envelope) ? kStatusOk : kStatusSerialization;
        }
        catch (...)
        {
            return kStatusPanic;
        }
    }

    std::int32_t EZF_PLUGIN_CALL plugin_handle_endpoint_raw(
        void *context, AbiSlice request, PluginCancellationV2 cancellation,
        AbiBuffer *metadata_out, AbiBuffer *body_out) noexcept
    {
        if (context == nullptr || metadata_out == nullptr || body_out == nullptr ||
            request.ptr == nullptr || request.len == 0 || request.len > kMaxAbiBufferBytes)
        {
            return kStatusInvalidArgument;
        }
        *metadata_out = AbiBuffer{nullptr, 0, 0};
        *body_out = AbiBuffer{nullptr, 0, 0};
        if (cancelled(cancellation))
            return kStatusCancelled;

        const auto *plugin = static_cast<PluginContext *>(context);
        if (!plugin->loaded)
            return kStatusNotInitialized;

        try
        {
            const std::string_view request_json(
                reinterpret_cast<const char *>(request.ptr), request.len);
            std::string endpoint_id;
            std::string method;
            std::string raw_path;
            if (!json_string_field(request_json, "endpoint_id", endpoint_id) ||
                !json_string_field(request_json, "method", method) ||
                !json_string_field(request_json, "raw_path", raw_path))
            {
                return kStatusSerialization;
            }

            std::string metadata;
            std::string_view body;
            if (endpoint_id == kEndpointId && method == "Get" && raw_path == kEndpointPath)
            {
                metadata = endpoint_success_metadata();
                body = kPingBody;
            }
            else
            {
                const std::string detail = "Unknown or unsupported endpoint: " + endpoint_id;
                metadata = endpoint_error_envelope(404, "plugin_endpoint_not_supported",
                                                   "The plugin endpoint is not supported", detail);
            }

            if (!write_buffer(metadata_out, metadata))
                return kStatusSerialization;
            if (!body.empty() && !write_buffer(body_out, body))
            {
                std::free(metadata_out->ptr);
                *metadata_out = AbiBuffer{nullptr, 0, 0};
                return kStatusSerialization;
            }
            return kStatusOk;
        }
        catch (...)
        {
            if (metadata_out->ptr != nullptr)
            {
                std::free(metadata_out->ptr);
                *metadata_out = AbiBuffer{nullptr, 0, 0};
            }
            if (body_out->ptr != nullptr)
            {
                std::free(body_out->ptr);
                *body_out = AbiBuffer{nullptr, 0, 0};
            }
            return kStatusPanic;
        }
    }

    std::int32_t EZF_PLUGIN_CALL plugin_execute_database(void *, AbiSlice,
                                                         PluginCancellationV2,
                                                         AbiBuffer *response_out) noexcept
    {
        if (response_out != nullptr)
            *response_out = AbiBuffer{nullptr, 0, 0};
        // The smoke plugin intentionally exposes no database capability.
        return kStatusPluginError;
    }

    std::int32_t EZF_PLUGIN_CALL plugin_on_session_closed(void *context, AbiSlice,
                                                          PluginCancellationV2 cancellation,
                                                          AbiBuffer *response_out) noexcept
    {
        if (context == nullptr || response_out == nullptr)
            return kStatusInvalidArgument;
        if (cancelled(cancellation))
            return kStatusCancelled;
        return write_buffer(response_out, R"json({"Ok":null})json") ? kStatusOk : kStatusSerialization;
    }

    std::int32_t EZF_PLUGIN_CALL plugin_on_unload(void *context, PluginCancellationV2 cancellation) noexcept
    {
        if (context == nullptr)
            return kStatusInvalidArgument;
        if (cancelled(cancellation))
            return kStatusCancelled;
        static_cast<PluginContext *>(context)->loaded = false;
        return kStatusOk;
    }

    void EZF_PLUGIN_CALL plugin_free_buffer(AbiBuffer buffer) noexcept
    {
        std::free(buffer.ptr);
    }

    std::int32_t EZF_PLUGIN_CALL plugin_destroy(PluginInstanceV2 *instance,
                                                PluginCancellationV2 cancellation) noexcept
    {
        if (instance == nullptr || instance->context == nullptr)
            return kStatusInvalidArgument;
        if (cancelled(cancellation))
            return kStatusCancelled;
        auto *context = static_cast<PluginContext *>(instance->context);
        instance->context = nullptr;
        delete context;
        delete instance;
        return kStatusOk;
    }

    const PluginVTableV2Ext kVTable{
        {
            kAbiVersionV2,
            static_cast<std::uint32_t>(sizeof(PluginVTableV2Ext)),
            &plugin_name,
            &plugin_manifest,
            &plugin_on_load,
            &plugin_is_loaded,
            &plugin_handle_endpoint,
            &plugin_execute_database,
            &plugin_on_session_closed,
            &plugin_on_unload,
            &plugin_free_buffer,
            &plugin_destroy,
        },
        &plugin_handle_endpoint_raw,
    };

} // namespace

extern "C" EZF_PLUGIN_EXPORT ezf::plugin_abi::PluginInstanceV2 *EZF_PLUGIN_CALL
InstantiateV2(const ezf::plugin_abi::PluginHostServicesV2 *host_services) noexcept
{
    using namespace ezf::plugin_abi;
    if (host_services == nullptr || host_services->abi_version != kAbiVersionV2 ||
        host_services->struct_size < sizeof(PluginHostServicesV2))
    {
        return nullptr;
    }
    try
    {
        auto context = new (std::nothrow) PluginContext{};
        if (context == nullptr)
            return nullptr;
        auto instance = new (std::nothrow) PluginInstanceV2{
            kAbiVersionV2,
            static_cast<std::uint32_t>(sizeof(PluginInstanceV2)),
            context,
            &kVTable.base,
        };
        if (instance == nullptr)
        {
            delete context;
            return nullptr;
        }
        if (host_services->logger.emit != nullptr)
        {
            const std::string_view message = "Cpp23AbiSmokeTest initialized through Plugin ABI V2";
            host_services->logger.emit(3, AbiSlice{
                                              reinterpret_cast<const std::uint8_t *>(message.data()), message.size()});
        }
        return instance;
    }
    catch (...)
    {
        return nullptr;
    }
}
