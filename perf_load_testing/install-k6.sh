#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ "${1:-}" == "--check" ]]; then
  if command -v k6 >/dev/null 2>&1; then
    k6 version
    exit 0
  fi
  echo "k6 is not installed or not in PATH." >&2
  exit 2
fi

if command -v k6 >/dev/null 2>&1; then
  echo "k6 already installed: $(command -v k6)"
  k6 version
  exit 0
fi

uname_s="$(uname -s)"

case "$uname_s" in
  Darwin)
    if ! command -v brew >/dev/null 2>&1; then
      echo "Homebrew is required on macOS. Install Homebrew first, then rerun this script." >&2
      exit 2
    fi
    brew install k6
    ;;
  Linux)
    if command -v apt-get >/dev/null 2>&1; then
      if [[ ! -w /usr/share/keyrings || ! -w /etc/apt/sources.list.d ]]; then
        SUDO=sudo
      else
        SUDO=
      fi
      $SUDO apt-get update
      $SUDO apt-get install -y ca-certificates gnupg curl
      curl -fsSL https://dl.k6.io/key.gpg | $SUDO gpg --dearmor -o /usr/share/keyrings/k6-archive-keyring.gpg
      echo 'deb [signed-by=/usr/share/keyrings/k6-archive-keyring.gpg] https://dl.k6.io/deb stable main' | $SUDO tee /etc/apt/sources.list.d/k6.list >/dev/null
      $SUDO apt-get update
      $SUDO apt-get install -y k6
    elif command -v dnf >/dev/null 2>&1; then
      sudo dnf install -y https://dl.k6.io/rpm/repo.rpm
      sudo dnf install -y k6
    elif command -v yum >/dev/null 2>&1; then
      sudo yum install -y https://dl.k6.io/rpm/repo.rpm
      sudo yum install -y k6
    else
      echo "Unsupported Linux distribution. Install k6 using the official standalone binary or package instructions." >&2
      exit 2
    fi
    ;;
  *)
    echo "Unsupported OS: $uname_s" >&2
    echo "Install k6 manually and set K6_BIN=/path/to/k6." >&2
    exit 2
    ;;
esac

echo
k6 version
