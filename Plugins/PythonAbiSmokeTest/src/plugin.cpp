#include "ezf_plugin_abi_v2.h"
#include "embedded_python_source.hpp"

#define PY_SSIZE_T_CLEAN
#include <Python.h>

#include <cstdlib>
#include <cstring>
#include <mutex>
#include <new>
#include <string>
#include <string_view>
#include <utility>

namespace
{
    using namespace ezf::plugin_abi;

    struct PluginContext
    {
        bool loaded{true};
    };

    std::once_flag g_python_once;
    bool g_python_ready = false;
    PyObject *g_python_module = nullptr; // intentionally process-lifetime; CPython is not finalized by a plugin
    PyObject *g_python_name_fn = nullptr;
    PyObject *g_python_manifest_fn = nullptr;
    PyObject *g_python_endpoint_fn = nullptr;

    bool cancelled(PluginCancellationV2 cancellation) noexcept
    {
        return cancellation.is_cancelled != nullptr &&
               cancellation.is_cancelled(cancellation.context);
    }

    bool write_buffer(AbiBuffer *out, std::string_view text) noexcept
    {
        if (out == nullptr || text.size() > kMaxAbiBufferBytes)
            return false;
        *out = AbiBuffer{nullptr, 0, 0};
        if (text.empty())
            return true;
        auto *ptr = static_cast<std::uint8_t *>(std::malloc(text.size()));
        if (ptr == nullptr)
            return false;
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

    std::string endpoint_success_envelope(std::string_view body)
    {
        return std::string("{\"Ok\":{\"status\":200,\"content_type\":\"application/json\",\"headers\":[],\"body\":") +
               json_quote(body) + "}}";
    }

    std::string endpoint_success_metadata()
    {
        return R"json({"Ok":{"status":200,"content_type":"application/json","headers":[],"body":""}})json";
    }

    std::string endpoint_error_envelope(std::uint16_t status, std::string_view code,
                                        std::string_view user_message, std::string_view details)
    {
        return std::string("{\"Err\":{\"status\":") + std::to_string(status) +
               ",\"code\":" + json_quote(code) +
               ",\"user_message\":" + json_quote(user_message) +
               ",\"detailed_message\":" + json_quote(details) + "}}";
    }

    bool initialize_python() noexcept
    {
        try
        {
            std::call_once(g_python_once, []()
                           {
            const bool initialized_here = Py_IsInitialized() == 0;
            if (initialized_here) {
                // Use isolated initialization: host environment variables (PYTHONHOME,
                // PYTHONPATH, virtual-environment sitecustomize) must not silently redirect the
                // embedded interpreter to a different Python installation.
                PyConfig config;
                PyConfig_InitIsolatedConfig(&config);
                config.use_environment = 0;
                config.site_import = 0;
                config.install_signal_handlers = 0;
                const PyStatus init_status = Py_InitializeFromConfig(&config);
                const bool initialization_failed = PyStatus_Exception(init_status) != 0;
                PyConfig_Clear(&config);
                if (initialization_failed) return;
            }
            if (Py_IsInitialized() == 0) return;

            const PyGILState_STATE gil = PyGILState_Ensure();
            PyObject* module = PyModule_New("ezf_python_abi_smoke");
            PyObject* code = Py_CompileString(
                ezf_python_plugin_detail::kEmbeddedPythonSource,
                "<ezf-python-abi-plugin>", Py_file_input);
            PyObject* evaluated = nullptr;
            if (module != nullptr && code != nullptr) {
                PyObject* globals = PyModule_GetDict(module); // borrowed
                evaluated = PyEval_EvalCode(code, globals, globals);
            }
            Py_XDECREF(code);
            Py_XDECREF(evaluated);

            if (module != nullptr && !PyErr_Occurred()) {
                PyObject* name_fn = PyObject_GetAttrString(module, "plugin_name");
                PyObject* manifest_fn = PyObject_GetAttrString(module, "manifest_json");
                PyObject* endpoint_fn = PyObject_GetAttrString(module, "handle_endpoint");
                if (name_fn != nullptr && manifest_fn != nullptr && endpoint_fn != nullptr &&
                    PyCallable_Check(name_fn) && PyCallable_Check(manifest_fn) &&
                    PyCallable_Check(endpoint_fn)) {
                    g_python_module = module;
                    g_python_name_fn = name_fn;
                    g_python_manifest_fn = manifest_fn;
                    g_python_endpoint_fn = endpoint_fn;
                    g_python_ready = true;
                    module = nullptr;
                    name_fn = nullptr;
                    manifest_fn = nullptr;
                    endpoint_fn = nullptr;
                }
                Py_XDECREF(name_fn);
                Py_XDECREF(manifest_fn);
                Py_XDECREF(endpoint_fn);
            }
            Py_XDECREF(module);
            if (PyErr_Occurred()) PyErr_Print();
            PyGILState_Release(gil);
            // Keep CPython alive beyond this plugin's unload. Finalizing an interpreter from a
            // dynamically unloaded plugin is unsafe and would break other embedded users.
            if (initialized_here) (void)PyEval_SaveThread(); });
            return g_python_ready;
        }
        catch (...)
        {
            return false;
        }
    }

    bool python_call_string(PyObject *callable, std::string &output) noexcept
    {
        if (callable == nullptr || !initialize_python())
            return false;
        const PyGILState_STATE gil = PyGILState_Ensure();
        bool ok = false;
        try
        {
            PyObject *result = PyObject_CallObject(callable, nullptr);
            if (result != nullptr && PyUnicode_Check(result))
            {
                Py_ssize_t size = 0;
                const char *value = PyUnicode_AsUTF8AndSize(result, &size);
                if (value != nullptr && size >= 0)
                {
                    output.assign(value, static_cast<std::size_t>(size));
                    ok = output.size() <= kMaxAbiBufferBytes;
                }
            }
            Py_XDECREF(result);
        }
        catch (...)
        {
            ok = false;
        }
        if (PyErr_Occurred())
            PyErr_Print();
        PyGILState_Release(gil);
        return ok;
    }

    bool python_endpoint(std::string_view request_json, int &status, std::string &body) noexcept
    {
        if (!initialize_python() || request_json.empty() || request_json.size() > kMaxAbiBufferBytes)
        {
            return false;
        }
        const PyGILState_STATE gil = PyGILState_Ensure();
        bool ok = false;
        PyObject *request = nullptr;
        PyObject *result = nullptr;
        try
        {
            request = PyUnicode_DecodeUTF8(
                request_json.data(), static_cast<Py_ssize_t>(request_json.size()), "strict");
            result = request != nullptr
                         ? PyObject_CallFunctionObjArgs(g_python_endpoint_fn, request, nullptr)
                         : nullptr;
            if (result != nullptr && PyTuple_Check(result) && PyTuple_Size(result) == 2)
            {
                PyObject *status_obj = PyTuple_GetItem(result, 0); // borrowed
                PyObject *body_obj = PyTuple_GetItem(result, 1);   // borrowed
                if (PyLong_Check(status_obj) && PyUnicode_Check(body_obj))
                {
                    const long status_long = PyLong_AsLong(status_obj);
                    Py_ssize_t body_size = 0;
                    const char *body_utf8 = PyUnicode_AsUTF8AndSize(body_obj, &body_size);
                    if (!PyErr_Occurred() && status_long >= 100 && status_long <= 599 &&
                        body_utf8 != nullptr && body_size >= 0 &&
                        static_cast<std::size_t>(body_size) <= kMaxAbiBufferBytes)
                    {
                        status = static_cast<int>(status_long);
                        body.assign(body_utf8, static_cast<std::size_t>(body_size));
                        ok = true;
                    }
                }
            }
        }
        catch (...)
        {
            ok = false;
        }
        Py_XDECREF(result);
        Py_XDECREF(request);
        if (PyErr_Occurred())
            PyErr_Print();
        PyGILState_Release(gil);
        return ok;
    }

    std::int32_t EZF_PLUGIN_CALL plugin_name(void *context, PluginCancellationV2 cancellation,
                                             AbiBuffer *response_out) noexcept
    {
        if (context == nullptr || response_out == nullptr)
            return kStatusInvalidArgument;
        *response_out = AbiBuffer{nullptr, 0, 0};
        if (cancelled(cancellation))
            return kStatusCancelled;
        try
        {
            std::string name;
            if (!python_call_string(g_python_name_fn, name))
                return kStatusPluginError;
            return write_buffer(response_out, json_quote(name)) ? kStatusOk : kStatusSerialization;
        }
        catch (...)
        {
            return kStatusPanic;
        }
    }

    std::int32_t EZF_PLUGIN_CALL plugin_manifest(void *context, PluginCancellationV2 cancellation,
                                                 AbiBuffer *response_out) noexcept
    {
        if (context == nullptr || response_out == nullptr)
            return kStatusInvalidArgument;
        *response_out = AbiBuffer{nullptr, 0, 0};
        if (cancelled(cancellation))
            return kStatusCancelled;
        std::string manifest;
        if (!python_call_string(g_python_manifest_fn, manifest))
            return kStatusPluginError;
        return write_buffer(response_out, manifest) ? kStatusOk : kStatusSerialization;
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

    std::int32_t make_endpoint_response(void *context, AbiSlice request,
                                        PluginCancellationV2 cancellation,
                                        std::string &metadata, std::string &body)
    {
        if (context == nullptr || request.ptr == nullptr || request.len == 0 ||
            request.len > kMaxAbiBufferBytes)
            return kStatusInvalidArgument;
        if (cancelled(cancellation))
            return kStatusCancelled;
        if (!static_cast<PluginContext *>(context)->loaded)
            return kStatusNotInitialized;

        int status = 500;
        if (!python_endpoint(std::string_view(reinterpret_cast<const char *>(request.ptr), request.len),
                             status, body))
        {
            metadata = endpoint_error_envelope(500, "python_plugin_error",
                                               "Python plugin endpoint failed",
                                               "The embedded Python handler failed or returned an invalid response");
            body.clear();
            return kStatusOk;
        }
        if (status == 200)
        {
            metadata = endpoint_success_metadata();
        }
        else
        {
            metadata = endpoint_error_envelope(static_cast<std::uint16_t>(status),
                                               "plugin_endpoint_not_supported",
                                               "The Python plugin endpoint is not supported",
                                               "The Python handler did not recognize this endpoint");
            body.clear();
        }
        return kStatusOk;
    }

    std::int32_t EZF_PLUGIN_CALL plugin_handle_endpoint(void *context, AbiSlice request,
                                                        PluginCancellationV2 cancellation,
                                                        AbiBuffer *response_out) noexcept
    {
        if (response_out == nullptr)
            return kStatusInvalidArgument;
        *response_out = AbiBuffer{nullptr, 0, 0};
        try
        {
            std::string metadata;
            std::string body;
            const auto status = make_endpoint_response(context, request, cancellation, metadata, body);
            if (status != kStatusOk)
                return status;
            std::string envelope;
            // The Python handler's valid endpoint returns 200; encode its body with the legacy V2 wire shape.
            if (!body.empty())
                envelope = endpoint_success_envelope(body);
            else
                envelope = metadata;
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
        if (metadata_out == nullptr || body_out == nullptr)
            return kStatusInvalidArgument;
        *metadata_out = AbiBuffer{nullptr, 0, 0};
        *body_out = AbiBuffer{nullptr, 0, 0};
        try
        {
            std::string metadata;
            std::string body;
            const auto status = make_endpoint_response(context, request, cancellation, metadata, body);
            if (status != kStatusOk)
                return status;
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
        return kStatusPluginError; // This smoke plugin intentionally has no database capability.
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

    void EZF_PLUGIN_CALL plugin_free_buffer(AbiBuffer buffer) noexcept { std::free(buffer.ptr); }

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
        return nullptr;
    if (!initialize_python())
        return nullptr;
    auto *context = new (std::nothrow) PluginContext{};
    if (context == nullptr)
        return nullptr;
    auto *instance = new (std::nothrow) PluginInstanceV2{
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
        constexpr std::string_view message = "PythonAbiSmokeTest initialized; endpoint handler is embedded CPython";
        host_services->logger.emit(3, AbiSlice{
                                          reinterpret_cast<const std::uint8_t *>(message.data()), message.size()});
    }
    return instance;
}
