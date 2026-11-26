"""Python implementation executed by the native EZF Plugin ABI V2 adapter.

The Rust host still loads a native shared library through InstantiateV2. This module contains the
plugin-specific behavior and is embedded into that library at build time by CMake.
"""

import json
import sys

PLUGIN_NAME = "PythonAbiSmokeTest"
ENDPOINT_ID = "python-abi-ping"
ENDPOINT_PATH = "/python-abi-smoke/ping"
CONTRACT_VERSION = 11


def plugin_name() -> str:
    return PLUGIN_NAME


def manifest_json() -> str:
    manifest = {
        "contract_version": CONTRACT_VERSION,
        "name": PLUGIN_NAME,
        "version": "0.1.0",
        "kind": "Domain",
        "endpoints": [
            {
                "id": ENDPOINT_ID,
                "method": "Get",
                "path": ENDPOINT_PATH,
                "authorization": "authenticated_only",
                "consumes": None,
                "produces": "application/json",
                "max_body_bytes": None,
                "query_parameters": [],
                "tag": "Python ABI Smoke Test",
                "summary": "Python ABI ping",
                "description": (
                    "Minimal endpoint used to verify that Python plugin behavior can be invoked "
                    "through the Rust PluginHost and Plugin ABI V2."
                ),
            }
        ],
    }
    return json.dumps(manifest, separators=(",", ":"), ensure_ascii=False)


def handle_endpoint(request_json: str) -> tuple[int, str]:
    """Return (HTTP status, JSON body) for one ABI request."""
    request = json.loads(request_json)
    if (
        request.get("endpoint_id") == ENDPOINT_ID
        and request.get("method") == "Get"
        and request.get("raw_path") == ENDPOINT_PATH
    ):
        payload = {
            "plugin": PLUGIN_NAME,
            "language": "Python",
            "abi_version": 2,
            "endpoint": "ping",
            "loaded": True,
            "python_version": ".".join(str(part) for part in sys.version_info[:3]),
            "message": "Python handler executed through the Rust PluginHost ABI V2 adapter",
        }
        return 200, json.dumps(payload, separators=(",", ":"), ensure_ascii=False)

    payload = {
        "error": "plugin_endpoint_not_supported",
        "endpoint_id": request.get("endpoint_id"),
        "path": request.get("raw_path"),
    }
    return 404, json.dumps(payload, separators=(",", ":"), ensure_ascii=False)
