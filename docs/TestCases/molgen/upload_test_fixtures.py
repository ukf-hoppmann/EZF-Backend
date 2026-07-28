#!/usr/bin/env python3
"""Validate and upload MolgenDB test fixtures through the existing REST API.

The script accepts either one JSON file or all JSON files directly contained in
a directory. Directory uploads use filename order so numbered fixture suites
remain deterministic. Credentials are accepted only through arguments or
environment variables and are never printed.
"""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from urllib import error, parse, request


DEFAULT_DB_CONTAINER = "ezf-dev-db-1"
DEFAULT_EDGE_CASE_FILE = Path(__file__).with_name("05_edge_cases.sql")
MAX_ERROR_BODY_LENGTH = 4_000


class FixtureUploadError(RuntimeError):
    """Report an expected fixture, HTTP, or local database execution failure."""


def discover_fixture_paths(
    fixture_file: Path | None,
    fixture_directory: Path | None,
) -> list[Path]:
    """Return the selected JSON fixtures in deterministic upload order."""
    if (fixture_file is None) == (fixture_directory is None):
        raise FixtureUploadError(
            "Select exactly one source with --file or --directory."
        )

    if fixture_file is not None:
        if not fixture_file.is_file():
            raise FixtureUploadError(f"Fixture file not found: {fixture_file}")
        if fixture_file.suffix.lower() != ".json":
            raise FixtureUploadError(f"Fixture must be a JSON file: {fixture_file}")
        return [fixture_file]

    if fixture_directory is None or not fixture_directory.is_dir():
        raise FixtureUploadError(
            f"Fixture directory not found: {fixture_directory}"
        )

    fixtures = sorted(
        (
            path
            for path in fixture_directory.iterdir()
            if path.is_file() and path.suffix.lower() == ".json"
        ),
        key=lambda path: path.name,
    )
    if not fixtures:
        raise FixtureUploadError(
            f"No JSON fixture files found in: {fixture_directory}"
        )
    return fixtures


def load_fixture(path: Path) -> bytes:
    """Read one fixture and return normalized UTF-8 JSON after local validation."""
    try:
        document = json.loads(path.read_text(encoding="utf-8"))
    except OSError as exc:
        raise FixtureUploadError(f"Could not read {path}: {exc}") from exc
    except json.JSONDecodeError as exc:
        raise FixtureUploadError(
            f"Invalid JSON in {path} at line {exc.lineno}, column {exc.colno}: "
            f"{exc.msg}"
        ) from exc

    if not isinstance(document, dict):
        raise FixtureUploadError(
            f"Fixture root must be a JSON object: {path}"
        )

    return json.dumps(
        document,
        ensure_ascii=False,
        separators=(",", ":"),
    ).encode("utf-8")


def post_fixture(
    base_url: str,
    endpoint: str,
    payload: bytes,
    timeout: float,
    api_key: str | None = None,
) -> str:
    """POST one fixture without exposing the API key in progress output."""
    url = f"{base_url.rstrip('/')}{endpoint}"
    if api_key is not None:
        url = f"{url}?{parse.urlencode({'api_key': api_key})}"

    http_request = request.Request(
        url,
        data=payload,
        headers={"Content-Type": "application/json"},
        method="POST",
    )

    try:
        with request.urlopen(http_request, timeout=timeout) as response:
            body = response.read().decode("utf-8", errors="replace")
            if not 200 <= response.status < 300:
                raise FixtureUploadError(
                    f"{endpoint} returned HTTP {response.status}: "
                    f"{body[:MAX_ERROR_BODY_LENGTH]}"
                )
            return body
    except error.HTTPError as exc:
        body = exc.read().decode("utf-8", errors="replace")
        raise FixtureUploadError(
            f"{endpoint} returned HTTP {exc.code}: "
            f"{body[:MAX_ERROR_BODY_LENGTH]}"
        ) from exc
    except error.URLError as exc:
        raise FixtureUploadError(
            f"Could not reach MolgenDB at {base_url}: {exc.reason}"
        ) from exc


def apply_edge_cases(sql_file: Path, container: str) -> None:
    """Execute the explicit edge-case fixture inside the local SQL Server container."""
    if not sql_file.is_file():
        raise FixtureUploadError(f"Edge-case SQL file not found: {sql_file}")

    try:
        sql = sql_file.read_text(encoding="utf-8")
    except OSError as exc:
        raise FixtureUploadError(f"Could not read {sql_file}: {exc}") from exc

    container_command = (
        'export SQLCMDPASSWORD="$MSSQL_SA_PASSWORD"; '
        'tool="/opt/mssql-tools18/bin/sqlcmd"; '
        'if [ ! -x "$tool" ]; then tool="/opt/mssql-tools/bin/sqlcmd"; fi; '
        '"$tool" -S localhost -U sa -C -d molgendb -b'
    )

    try:
        result = subprocess.run(
            [
                "docker",
                "exec",
                "-i",
                container,
                "/bin/bash",
                "-lc",
                container_command,
            ],
            input=sql,
            text=True,
            capture_output=True,
            check=False,
        )
    except OSError as exc:
        raise FixtureUploadError(
            f"Could not execute Docker for edge cases: {exc}"
        ) from exc

    if result.returncode != 0:
        details = (result.stderr or result.stdout).strip()
        raise FixtureUploadError(
            f"Edge-case SQL failed in container {container}: "
            f"{details[:MAX_ERROR_BODY_LENGTH]}"
        )


def build_parser() -> argparse.ArgumentParser:
    """Build the command-line contract for repeatable fixture loading."""
    parser = argparse.ArgumentParser(
        description=(
            "Validate and upload one MolgenDB JSON fixture or all JSON fixtures "
            "directly contained in a directory."
        ),
        epilog=(
            "Environment alternatives: MOLGENDB_BASE_URL, MOLGENDB_API_KEY, "
            "MOLGENDB_DB_CONTAINER."
        ),
    )
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument(
        "--file",
        type=Path,
        help="Upload exactly one JSON fixture.",
    )
    source.add_argument(
        "--directory",
        type=Path,
        help="Upload all directly contained JSON files in filename order.",
    )
    parser.add_argument(
        "--base-url",
        default=os.environ.get("MOLGENDB_BASE_URL"),
        help="MolgenDB API base URL without /analysis/upload.",
    )
    parser.add_argument(
        "--api-key",
        default=os.environ.get("MOLGENDB_API_KEY"),
        help="MolgenDB API key; prefer the MOLGENDB_API_KEY environment variable.",
    )
    parser.add_argument(
        "--validate-only",
        action="store_true",
        help="Validate fixtures through /validation/upload without persisting them.",
    )
    parser.add_argument(
        "--apply-edge-cases",
        action="store_true",
        help="Apply the SQL edge-case fixture after successful JSON uploads.",
    )
    parser.add_argument(
        "--edge-case-file",
        type=Path,
        default=DEFAULT_EDGE_CASE_FILE,
        help=f"SQL fixture used by --apply-edge-cases (default: {DEFAULT_EDGE_CASE_FILE.name}).",
    )
    parser.add_argument(
        "--db-container",
        default=os.environ.get("MOLGENDB_DB_CONTAINER", DEFAULT_DB_CONTAINER),
        help=f"Local SQL Server container (default: {DEFAULT_DB_CONTAINER}).",
    )
    parser.add_argument(
        "--timeout",
        type=float,
        default=30.0,
        help="HTTP timeout in seconds (default: 30).",
    )
    return parser


def run(arguments: argparse.Namespace) -> None:
    """Validate all inputs first, then perform ordered remote side effects."""
    if not arguments.base_url:
        raise FixtureUploadError(
            "Provide --base-url or set MOLGENDB_BASE_URL."
        )
    if arguments.timeout <= 0:
        raise FixtureUploadError("--timeout must be greater than zero.")
    if not arguments.validate_only and not arguments.api_key:
        raise FixtureUploadError(
            "Provide --api-key or set MOLGENDB_API_KEY for uploads."
        )
    if arguments.validate_only and arguments.apply_edge_cases:
        raise FixtureUploadError(
            "--apply-edge-cases cannot be combined with --validate-only."
        )

    fixtures = discover_fixture_paths(arguments.file, arguments.directory)
    payloads = [(path, load_fixture(path)) for path in fixtures]

    for path, payload in payloads:
        print(f"Validating {path.name} ...")
        post_fixture(
            arguments.base_url,
            "/validation/upload",
            payload,
            arguments.timeout,
        )

    if arguments.validate_only:
        print(f"Validated {len(payloads)} fixture(s); no data was persisted.")
        return

    for path, payload in payloads:
        print(f"Uploading {path.name} ...")
        response = post_fixture(
            arguments.base_url,
            "/analysis/upload",
            payload,
            arguments.timeout,
            arguments.api_key,
        )
        if response:
            print(f"Uploaded {path.name}: {response[:500]}")
        else:
            print(f"Uploaded {path.name}.")

    if arguments.apply_edge_cases:
        print(f"Applying {arguments.edge_case_file.name} ...")
        apply_edge_cases(arguments.edge_case_file, arguments.db_container)
        print(f"Applied {arguments.edge_case_file.name}.")

    print(f"Completed {len(payloads)} fixture upload(s).")


def main(argv: list[str] | None = None) -> int:
    """Run the command and convert expected failures into a concise exit status."""
    parser = build_parser()
    arguments = parser.parse_args(argv)

    try:
        run(arguments)
    except FixtureUploadError as exc:
        print(f"Error: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
