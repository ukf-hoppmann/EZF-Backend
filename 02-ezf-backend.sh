#!/usr/bin/env bash
# Secure command center for the EZF backend.
#
# This script manages Rocket's secret_key in a protected file and starts
# administrative backend commands with the same configuration.

set -Eeuo pipefail
IFS=$'\n\t'
umask 077

readonly SCRIPT_NAME="$(basename -- "$0")"
readonly SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"

PROJECT_DIR="${EZFBACKEND_PROJECT_DIR:-$SCRIPT_DIR}"
if [[ "$PROJECT_DIR" != /* ]]; then
    PROJECT_DIR="$PWD/$PROJECT_DIR"
fi
[[ -d "$PROJECT_DIR" ]] || {
    printf 'Error: Project directory not found: %s\n' "$PROJECT_DIR" >&2
    exit 2
}
PROJECT_DIR="$(cd -- "$PROJECT_DIR" && pwd -P)"

SECRET_DIR="${EZFBACKEND_SECRET_DIR:-$PROJECT_DIR/.secrets}"
if [[ "$SECRET_DIR" != /* ]]; then
    SECRET_DIR="$PROJECT_DIR/$SECRET_DIR"
fi

SECRET_FILE="${EZFBACKEND_SECRET_FILE:-$SECRET_DIR/rocket.secret-key}"
if [[ "$SECRET_FILE" != /* ]]; then
    SECRET_FILE="$PROJECT_DIR/$SECRET_FILE"
fi

BACKEND_BINARY="${EZFBACKEND_BINARY:-}"
BACKEND_WORKDIR="${EZFBACKEND_WORKDIR:-$PROJECT_DIR}"

usage() {
    cat <<USAGE
Usage:
  $SCRIPT_NAME init
  $SCRIPT_NAME status
  $SCRIPT_NAME connect
  $SCRIPT_NAME sysuser
  $SCRIPT_NAME import [--dir] [--template] <path> [<additional-json-file> ...]
  $SCRIPT_NAME export [--template] <target-directory>
  $SCRIPT_NAME server [additional BackendSrv arguments ...]
  $SCRIPT_NAME raw <BackendSrv arguments ...>
  $SCRIPT_NAME help

Commands:
  init       Creates .secrets/rocket.secret-key if the file does not exist.
  status     Shows paths and the selected startup method, but never the key.
  connect    Runs the protected database connection test.
  sysuser    Creates or updates the protected system user.
  import     Imports JSON files or, with --dir, an entire directory.
  export     Exports data; with --template, exports templates.
  server     Starts the API with the stored Rocket secret_key.
  raw        Passes arguments to BackendSrv without modification.

Environment variables:
  EZFBACKEND_PROJECT_DIR   Project root; default: directory of this script
  EZFBACKEND_SECRET_DIR    Secret directory; default: <project>/.secrets
  EZFBACKEND_SECRET_FILE   Secret file; default: <secret-dir>/rocket.secret-key
  EZFBACKEND_BINARY        Optional explicit path to the BackendSrv binary
  EZFBACKEND_WORKDIR       Working directory for EZFBACKEND_BINARY

Examples:
  ./$SCRIPT_NAME init
  ./$SCRIPT_NAME connect
  ./$SCRIPT_NAME sysuser
  ./$SCRIPT_NAME import patient.json process.json
  ./$SCRIPT_NAME import --dir ./import-data
  ./$SCRIPT_NAME import --template process-template.json
  ./$SCRIPT_NAME export --template ./export
  ./$SCRIPT_NAME server
USAGE
}

fail() {
    printf 'Error: %s\n' "$*" >&2
    exit 1
}

require_command() {
    command -v "$1" >/dev/null 2>&1 || fail "Required command not found: $1"
}

validate_secret_value() {
    local value="$1"
    local length="${#value}"

    case "$length" in
        44|88)
            [[ "$value" =~ ^[A-Za-z0-9+/]+={0,2}$ ]] || return 1
            ;;
        64)
            [[ "$value" =~ ^[0-9A-Fa-f]{64}$ ]] || return 1
            ;;
        *)
            return 1
            ;;
    esac
}

create_secret() {
    require_command install
    require_command mktemp
    require_command openssl
    require_command tr

    if [[ -L "$SECRET_DIR" ]]; then
        fail "The secret directory must not be a symbolic link: $SECRET_DIR"
    fi

    install -d -m 700 -- "$SECRET_DIR"

    if [[ -e "$SECRET_FILE" || -L "$SECRET_FILE" ]]; then
        [[ -f "$SECRET_FILE" && ! -L "$SECRET_FILE" ]] \
            || fail "The existing secret source is not a regular file: $SECRET_FILE"
        chmod 600 "$SECRET_FILE"
        printf 'The secret file already exists and was not overwritten:\n%s\n' "$SECRET_FILE"
        return 0
    fi

    local temporary_file=''
    temporary_file="$(mktemp "$SECRET_DIR/.rocket.secret-key.XXXXXX")"
    trap '[[ -z "${temporary_file:-}" ]] || rm -f -- "$temporary_file"' RETURN

    chmod 600 "$temporary_file"
    openssl rand -base64 64 | tr -d '\r\n' > "$temporary_file"
    printf '\n' >> "$temporary_file"

    local generated_secret
    generated_secret="$(cat -- "$temporary_file")"
    validate_secret_value "$generated_secret" \
        || fail 'The generated Rocket secret_key has an invalid format.'

    # The hard link creates the destination atomically and without overwriting it.
    if ! ln -- "$temporary_file" "$SECRET_FILE" 2>/dev/null; then
        fail "The secret file could not be created atomically or already exists: $SECRET_FILE"
    fi

    rm -f -- "$temporary_file"
    temporary_file=''
    trap - RETURN
    chmod 600 "$SECRET_FILE"

    printf 'A new Rocket secret_key was created securely:\n%s\n' "$SECRET_FILE"
}

read_secret() {
    [[ -f "$SECRET_FILE" && ! -L "$SECRET_FILE" ]] \
        || fail "The secret file is missing or is not a regular file. Run this first: $SCRIPT_NAME init"

    [[ -O "$SECRET_FILE" ]] \
        || fail "The secret file is not owned by the current user: $SECRET_FILE"

    chmod 700 "$SECRET_DIR"
    chmod 600 "$SECRET_FILE"

    local value
    value="$(cat -- "$SECRET_FILE")"

    [[ "$value" != *$'\n'* && "$value" != *$'\r'* ]] \
        || fail 'The secret file may contain only one key and trailing line endings.'

    validate_secret_value "$value" \
        || fail 'The secret file does not contain a valid Rocket secret_key.'

    printf '%s' "$value"
}

load_secret_environment() {
    local secret_value
    secret_value="$(read_secret)"

    # ROCKET_SECRET_KEY determines Rocket's effective key. The CLI credential is
    # deliberately passed only as a file path so that the key does not appear in argv.
    export ROCKET_SECRET_KEY="$secret_value"
    export EZFBACKEND_CLI_SECRET_KEY_FILE="$SECRET_FILE"
    unset EZFBACKEND_CLI_SECRET_KEY || true
    export EZFBACKEND_HOME="${EZFBACKEND_HOME:-$PROJECT_DIR}"
}

backend_source_description() {
    if [[ -n "$BACKEND_BINARY" ]]; then
        printf 'explicit binary: %s' "$BACKEND_BINARY"
    elif [[ -x "$PROJECT_DIR/deployment/release/run.sh" ]]; then
        printf 'deployment runner: %s' "$PROJECT_DIR/deployment/release/run.sh"
    elif [[ -x "$PROJECT_DIR/target/release/BackendSrv" ]]; then
        printf 'release binary: %s' "$PROJECT_DIR/target/release/BackendSrv"
    elif [[ -x "$PROJECT_DIR/BackendSrv" ]]; then
        printf 'dockerized release binary: %s' "$PROJECT_DIR/BackendSrv"
    elif command -v cargo >/dev/null 2>&1; then
        printf 'Cargo: cargo run -p BackendSrv --release'
    else
        printf 'not found'
    fi
}

run_backend() {
    local -a backend_arguments=("$@")

    if [[ -n "$BACKEND_BINARY" ]]; then
        [[ -x "$BACKEND_BINARY" ]] \
            || fail "EZFBACKEND_BINARY is not executable: $BACKEND_BINARY"
        [[ -d "$BACKEND_WORKDIR" ]] \
            || fail "EZFBACKEND_WORKDIR does not exist: $BACKEND_WORKDIR"
        cd -- "$BACKEND_WORKDIR"
        exec "$BACKEND_BINARY" "${backend_arguments[@]}"
    fi

    if [[ -x "$PROJECT_DIR/deployment/release/run.sh" ]]; then
        cd -- "$PROJECT_DIR/deployment/release"
        exec ./run.sh "${backend_arguments[@]}"
    fi

    if [[ -x "$PROJECT_DIR/target/release/BackendSrv" ]]; then
        cd -- "$PROJECT_DIR"
        exec "$PROJECT_DIR/target/release/BackendSrv" "${backend_arguments[@]}"
    fi

    if [[ -x "$PROJECT_DIR/BackendSrv" ]]; then
        cd -- "$PROJECT_DIR"
        exec "$PROJECT_DIR/BackendSrv" "${backend_arguments[@]}"
    fi
}

run_protected() {
    load_secret_environment
    run_backend "$@"
}

show_status() {
    printf 'Project directory : %s\n' "$PROJECT_DIR"
    printf 'Secret directory  : %s\n' "$SECRET_DIR"
    printf 'Secret file       : %s\n' "$SECRET_FILE"

    if [[ -f "$SECRET_FILE" && ! -L "$SECRET_FILE" ]]; then
        printf 'Secret status     : present\n'
    else
        printf 'Secret status     : missing (create it with "%s init")\n' "$SCRIPT_NAME"
    fi

    printf 'Backend startup   : '
    backend_source_description
    printf '\n'
}

join_with_commas() {
    local result="$1"
    shift

    local item
    for item in "$@"; do
        result+=",$item"
    done

    printf '%s' "$result"
}

command_import() {
    local directory_mode=0
    local template_mode=0

    while (( $# > 0 )); do
        case "$1" in
            --dir)
                directory_mode=1
                shift
                ;;
            --template)
                template_mode=1
                shift
                ;;
            --)
                shift
                break
                ;;
            -h|--help)
                usage
                exit 0
                ;;
            -*)
                fail "Unknown import option: $1"
                ;;
            *)
                break
                ;;
        esac
    done

    (( $# > 0 )) || fail 'import requires at least one path.'

    if (( directory_mode == 1 && $# != 1 )); then
        fail 'import --dir accepts exactly one directory.'
    fi

    local import_value
    import_value="$(join_with_commas "$@")"

    local -a arguments=("--import=$import_value")
    (( directory_mode == 1 )) && arguments+=(--dir)
    (( template_mode == 1 )) && arguments+=(--template)

    run_protected "${arguments[@]}"
}

command_export() {
    local template_mode=0

    while (( $# > 0 )); do
        case "$1" in
            --template)
                template_mode=1
                shift
                ;;
            --)
                shift
                break
                ;;
            -h|--help)
                usage
                exit 0
                ;;
            -*)
                fail "Unknown export option: $1"
                ;;
            *)
                break
                ;;
        esac
    done

    (( $# == 1 )) || fail 'export requires exactly one target directory.'

    local -a arguments=("--export=$1")
    (( template_mode == 1 )) && arguments+=(--template)

    run_protected "${arguments[@]}"
}

main() {
    local command="${1:-help}"
    (( $# == 0 )) || shift

    case "$command" in
        init)
            (( $# == 0 )) || fail 'init accepts no additional arguments.'
            create_secret
            ;;
        status)
            (( $# == 0 )) || fail 'status accepts no additional arguments.'
            show_status
            ;;
        connect)
            (( $# == 0 )) || fail 'connect accepts no additional arguments.'
            run_protected --connect
            ;;
        sysuser)
            (( $# == 0 )) || fail 'sysuser accepts no additional arguments.'
            run_protected --sysuser
            ;;
        import)
            command_import "$@"
            ;;
        export)
            command_export "$@"
            ;;
        server)
            load_secret_environment
            run_backend "$@"
            ;;
        raw)
            (( $# > 0 )) || fail 'raw requires at least one BackendSrv argument.'
            run_protected "$@"
            ;;
        help|-h|--help)
            usage
            ;;
        *)
            usage >&2
            fail "Unknown command: $command"
            ;;
    esac
}

main "$@"
