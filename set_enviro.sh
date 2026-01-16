#!/bin/bash

# Überprüfen, ob eine Version angegeben wurde
if [ -z "$1" ]; then
  echo "Please enter the version, e.g.: ./set_versions.sh 1.2.3 login_required docker"
  exit 1
fi

NEW_VERSION="$1"
LOGIN_REQUIRED=$2
DOCKERIZATION=$3
SWAGGER=$4

echo "Setup all package versions to: $NEW_VERSION"

# Funktion, um die Version in einer Cargo.toml zu setzen
set_version_in_toml() {
  local toml_file="$1"
  if [ -f "$toml_file" ]; then
    # Ersetzen der bestehenden Version durch die neue Version
    sed -i.bak -E "s/^version = \".*\"/version = \"$NEW_VERSION\"/" "$toml_file"
    echo "Updated: $toml_file"
  else
    echo "File not found: $toml_file"
  fi
}

set_login_in_toml() {
  local toml_file="$1"
  if [ -f "$toml_file" ]; then
    # Ersetzen der bestehenden Version durch die neue Version
    sed -i.bak -E "s/^default = \[\".*\"\]/default = \[\"$LOGIN_REQUIRED\"\]/" "$toml_file"
    echo "Updated: $toml_file for login requirement"
  else
    echo "File not found: $toml_file"
  fi
}

set_dockerization_in_toml() {
  local toml_file="$1"
  if [ -f "$toml_file" ]; then
    # Ersetzen der bestehenden Version durch die neue Version
    sed -i.bak -E '/^Common[[:space:]]*=/{s/(\[)"[^"]*"/\1\"'$DOCKERIZATION'\"/;}' "$toml_file"
    echo "Updated: $toml_file for dockerization requirement"
  else
    echo "File not found: $toml_file"
  fi
}

set_swagger_in_toml() {
  local toml_file="$1"
  if [ -f "$toml_file" ]; then
    # Ersetzen der bestehenden Version durch die neue Version
    sed -i.bak -E "s/\.\.\/UserApi\", features = \[\".*\"/\.\.\/UserApi\", features = \[\"$SWAGGER\"/" "$toml_file"
    echo "Updated: $toml_file for swagger requirement"
  else
    echo "File not found: $toml_file"
  fi
}

# Setze Version im Root-Cargo.toml
set_version_in_toml "Cargo.toml"

# Suche nach Workspace-Mitgliedern und setze deren Versionen
# Annahme: Unterordner mit Cargo.toml sind Workspace-Mitglieder
find . -name "Cargo*.toml" ! -path "./target/*" | while read -r file; do
  # Überspringe die Root-Datei, wenn sie bereits gesetzt wurde
  if [ "$file" != "./Cargo*.toml" ]; then
    set_version_in_toml "$file"
  fi
done

find . -name "Cargo.toml" ! -path "./target/*" | while read -r file; do
  # Überspringe die Root-Datei, wenn sie bereits gesetzt wurde
  if [ "$file" != "./Cargo.toml" ]; then
    set_dockerization_in_toml "$file"
  fi
done

find ./UserApi -name "Cargo.toml" ! -path "./target/*" | while read -r file; do
  # Überspringe die Root-Datei, wenn sie bereits gesetzt wurde
  if [ "$file" != "./Cargo.toml" ]; then
    set_login_in_toml "$file"
  fi
done

find ./BackendSrv -name "Cargo.toml" ! -path "./target/*" | while read -r file; do
  # Überspringe die Root-Datei, wenn sie bereits gesetzt wurde
  if [ "$file" != "./Cargo.toml" ]; then
    set_swagger_in_toml "$file"
  fi
done


echo "All versions and environment requirements has been updated."
