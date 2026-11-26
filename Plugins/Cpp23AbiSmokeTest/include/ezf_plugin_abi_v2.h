#pragma once

// Minimal C++23 mirror of EZF's stable PluginAbi V2 declarations.
// Keep field order, integer widths, pointer constness and callback signatures in sync with
// PluginAbi/src/lib.rs. No C++ standard-library types cross this ABI.

#include <cstddef>
#include <cstdint>

#if defined(_WIN32)
#define EZF_PLUGIN_EXPORT __declspec(dllexport)
#define EZF_PLUGIN_CALL __cdecl
#else
#define EZF_PLUGIN_EXPORT __attribute__((visibility("default")))
#define EZF_PLUGIN_CALL
#endif

namespace ezf::plugin_abi
{
    inline constexpr std::uint32_t kAbiVersionV2 = 2;
    inline constexpr std::uint32_t kPluginContractVersion = 11; // PluginContracts::ApiContract::PLUGIN_CONTRACT_VERSION
    inline constexpr std::size_t kMaxAbiBufferBytes = 64u * 1024u * 1024u;

    inline constexpr std::int32_t kStatusOk = 0;
    inline constexpr std::int32_t kStatusInvalidArgument = -1;
    inline constexpr std::int32_t kStatusPanic = -2;
    inline constexpr std::int32_t kStatusNotInitialized = -3;
    inline constexpr std::int32_t kStatusSerialization = -4;
    inline constexpr std::int32_t kStatusPluginError = -5;
    inline constexpr std::int32_t kStatusCancelled = -6;

    struct AbiSlice
    {
        const std::uint8_t *ptr;
        std::size_t len;
    };

    struct AbiBuffer
    {
        std::uint8_t *ptr;
        std::size_t len;
        std::size_t capacity;
    };

    using PluginIsCancelledFnV2 = bool(EZF_PLUGIN_CALL *)(const void *context);
    struct PluginCancellationV2
    {
        const void *context;
        PluginIsCancelledFnV2 is_cancelled;
    };

    using PluginLogFnV2 = void(EZF_PLUGIN_CALL *)(std::uint8_t level, AbiSlice message);
    struct PluginLoggerV2
    {
        PluginLogFnV2 emit;
    };
    using PluginDatabaseExecuteFnV2 = std::int32_t(EZF_PLUGIN_CALL *)(
        AbiSlice request, PluginCancellationV2 cancellation, AbiBuffer *response_out);
    using PluginFreeBufferFnV2 = void(EZF_PLUGIN_CALL *)(AbiBuffer buffer);

    struct PluginHostServicesV2
    {
        std::uint32_t abi_version;
        std::uint32_t struct_size;
        PluginLoggerV2 logger;
        PluginDatabaseExecuteFnV2 database;
        PluginFreeBufferFnV2 database_free;
        AbiSlice plugin_directory;
    };

    using PluginNameFnV2 = std::int32_t(EZF_PLUGIN_CALL *)(
        void *context, PluginCancellationV2 cancellation, AbiBuffer *response_out);
    using PluginManifestFnV2 = std::int32_t(EZF_PLUGIN_CALL *)(
        void *context, PluginCancellationV2 cancellation, AbiBuffer *response_out);
    using PluginLoadFnV2 = std::int32_t(EZF_PLUGIN_CALL *)(
        void *context, PluginCancellationV2 cancellation);
    using PluginLoadedFnV2 = std::int32_t(EZF_PLUGIN_CALL *)(
        void *context, PluginCancellationV2 cancellation);
    using PluginEndpointFnV2 = std::int32_t(EZF_PLUGIN_CALL *)(
        void *context, AbiSlice request, PluginCancellationV2 cancellation, AbiBuffer *response_out);
    // Optional append-only ABI V2 extension: response metadata is the usual JSON-encoded
    // Result<PluginEndpointResponse, PluginEndpointError>, with an empty success body. The response
    // bytes are returned separately so the host need not JSON-escape and parse the body twice.
    using PluginEndpointRawFnV2 = std::int32_t(EZF_PLUGIN_CALL *)(
        void *context, AbiSlice request, PluginCancellationV2 cancellation,
        AbiBuffer *metadata_out, AbiBuffer *body_out);
    using PluginDatabaseFnV2 = std::int32_t(EZF_PLUGIN_CALL *)(
        void *context, AbiSlice request, PluginCancellationV2 cancellation, AbiBuffer *response_out);
    using PluginSessionClosedFnV2 = std::int32_t(EZF_PLUGIN_CALL *)(
        void *context, AbiSlice request, PluginCancellationV2 cancellation, AbiBuffer *response_out);

    struct PluginInstanceV2;
    using PluginDestroyFnV2 = std::int32_t(EZF_PLUGIN_CALL *)(
        PluginInstanceV2 *instance, PluginCancellationV2 cancellation);

    // Stable base V2 table. The smoke plugin appends PluginVTableV2Ext below and sets this
    // table's struct_size to the extended size, so current hosts use handle_endpoint_raw while older
    // hosts can still use the original handle_endpoint callback.
    struct PluginVTableV2
    {
        std::uint32_t abi_version;
        std::uint32_t struct_size;
        PluginNameFnV2 name;
        PluginManifestFnV2 manifest;
        PluginLoadFnV2 on_load;
        PluginLoadedFnV2 is_loaded;
        PluginEndpointFnV2 handle_endpoint;
        PluginDatabaseFnV2 execute_database;
        PluginSessionClosedFnV2 on_session_closed;
        PluginLoadFnV2 on_unload;
        PluginFreeBufferFnV2 free_buffer;
        PluginDestroyFnV2 destroy;
    };

    // Append-only extension. A host detects it using the larger struct_size stored in base.
    struct PluginVTableV2Ext
    {
        PluginVTableV2 base;
        PluginEndpointRawFnV2 handle_endpoint_raw;
    };

    struct PluginInstanceV2
    {
        std::uint32_t abi_version;
        std::uint32_t struct_size;
        void *context;
        const PluginVTableV2 *vtable;
    };

    using PluginCreateFnV2 = PluginInstanceV2 *(EZF_PLUGIN_CALL *)(const PluginHostServicesV2 *host_services);

} // namespace ezf::plugin_abi
