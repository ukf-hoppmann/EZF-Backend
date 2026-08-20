#!/usr/bin/env bash

set -Eeuo pipefail
IFS=$'\n\t'

usage() {
  cat <<'USAGE'
Usage:
  ./set_versions.sh <version> <login_feature> <docker_feature> <swagger_feature>

Example:
  ./set_versions.sh 1.2.3 login_required docker swagger

Notes:
  - Package versions below ./Plugins are never changed by this script.
  - Every plugin author must set the plugin package version explicitly.
USAGE
}

if (( $# != 4 )); then
  usage >&2
  exit 1
fi

NEW_VERSION="$1"
LOGIN_REQUIRED="$2"
DOCKERIZATION="$3"
SWAGGER="$4"

readonly PLUGIN_ROOT="./Plugins"

echo "Set all non-plugin package versions to: $NEW_VERSION"

is_plugin_manifest() {
  local toml_file="$1"

  case "$toml_file" in
    ./Plugins/*|Plugins/*)
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

# Ensure plugin versions are really author-managed. A plugin that inherits the
# workspace version would still change indirectly when the root version changes.
validate_explicit_plugin_versions() {
  [[ -d "$PLUGIN_ROOT" ]] || return 0

  local invalid=0
  local toml_file

  while IFS= read -r -d '' toml_file; do
    if grep -Eq \
      '^[[:space:]]*version[[:space:]]*\.[[:space:]]*workspace[[:space:]]*=[[:space:]]*true([[:space:]]*(#.*)?)?$' \
      "$toml_file" \
      || grep -Eq \
        '^[[:space:]]*version[[:space:]]*=[[:space:]]*\{[^}]*workspace[[:space:]]*=[[:space:]]*true[^}]*\}' \
        "$toml_file"; then
      printf '%s\n' \
        "ERROR: Plugin version inherits the workspace version: $toml_file" \
        "       Set an explicit package version, for example:" \
        "       version = \"0.1.0\"" >&2
      invalid=1
    fi
  done < <(
    find "$PLUGIN_ROOT" \
      -type f \
      -name 'Cargo.toml' \
      ! -path '*/target/*' \
      -print0
  )

  if (( invalid != 0 )); then
    exit 2
  fi
}

# Set the package version in a Cargo manifest, except for plugin manifests.
set_version_in_toml() {
  local toml_file="$1"

  if is_plugin_manifest "$toml_file"; then
    echo "Skipped plugin version (author-managed): $toml_file"
    return 0
  fi

  if [[ -f "$toml_file" ]]; then
    sed -i.bak -E \
      "s/^version = \".*\"/version = \"$NEW_VERSION\"/" \
      "$toml_file"
    echo "Updated version: $toml_file"
  else
    echo "File not found: $toml_file" >&2
  fi
}

set_login_in_toml() {
  local toml_file="$1"

  if [[ -f "$toml_file" ]]; then
    sed -i.bak -E \
      "s/^default = \[\".*\"\]/default = [\"$LOGIN_REQUIRED\"]/" \
      "$toml_file"
    echo "Updated login requirement: $toml_file"
  else
    echo "File not found: $toml_file" >&2
  fi
}

set_dockerization_in_toml() {
  local toml_file="$1"

  if [[ -f "$toml_file" ]]; then
    sed -i.bak -E \
      '/^Common[[:space:]]*=/{s/(\[)"[^"]*"/\1"'"$DOCKERIZATION"'"/;}' \
      "$toml_file"
    echo "Updated dockerization requirement: $toml_file"
  else
    echo "File not found: $toml_file" >&2
  fi
}

set_swagger_in_toml() {
  local toml_file="$1"

  if [[ -f "$toml_file" ]]; then
    sed -i.bak -E \
      "s|\.\./UserApi\", features = \[\".*\"|../UserApi\", features = [\"$SWAGGER\"|" \
      "$toml_file"
    echo "Updated Swagger requirement: $toml_file"
  else
    echo "File not found: $toml_file" >&2
  fi
}

validate_explicit_plugin_versions

# Update the root manifest first.
set_version_in_toml "Cargo.toml"

# Update all non-plugin Cargo manifests. The complete ./Plugins subtree is
# deliberately excluded so plugin versions remain under author control.
while IFS= read -r -d '' file; do
  [[ "$file" == "./Cargo.toml" ]] && continue
  set_version_in_toml "$file"
done < <(
  find . \
    -type f \
    -name 'Cargo*.toml' \
    ! -path './target/*' \
    ! -path './Plugins/*' \
    -print0
)

# Keep the previous environment behavior: dockerization settings are still
# adjusted in every Cargo.toml, including plugin manifests. Only plugin package
# versions are excluded from automatic changes.
while IFS= read -r -d '' file; do
  [[ "$file" == "./Cargo.toml" ]] && continue
  set_dockerization_in_toml "$file"
done < <(
  find . \
    -type f \
    -name 'Cargo.toml' \
    ! -path './target/*' \
    -print0
)

set_login_in_toml "./UserApi/Cargo.toml"
set_swagger_in_toml "./BackendSrv/Cargo.toml"

echo "All non-plugin versions and environment requirements have been updated."
echo "Plugin package versions were left unchanged and must be maintained by their authors."
