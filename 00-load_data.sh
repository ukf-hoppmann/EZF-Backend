#!/bin/bash

case "$1" in
  -d)
    MODE="docker"
    ;;
  -l)
    MODE="local"
    ;;
  *)
    echo "Usage: $0 -d | -l"
    echo "  -d  Daten über Docker laden"
    echo "  -l  Daten lokal laden"
    exit 1
    ;;
esac

case "$MODE" in
  docker)
    echo "Running docker exec to load data into the local backend..."
    docker exec ezf-dev-backend-1 bash ./02-ezf-backend.sh raw -u -d -i docs/TestCases
    ;;
  local)
    ./02-ezf-backend.sh raw -u -d -i docs/TestCases
    ;;
esac
