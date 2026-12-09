#!/bin/bash

usage() {
  echo "Usage: $0 load -d | -l"
  echo "       $0 run"
  echo "  load -d  Daten über Docker laden"
  echo "  load -l  Daten lokal laden"
  echo "  run      Server lokal starten (component-test-auth)"
  exit 1
}

case "$1" in
  load)
    case "$2" in
      -d)
        echo "Running docker exec to load data into the local backend..."
        docker exec ezf-dev-backend-1 bash ./02-ezf-backend.sh raw -u -d -i docs/TestCases
        ;;
      -l)
        ./02-ezf-backend.sh raw -u -d -i docs/TestCases
        ;;
      *)
        usage
        ;;
    esac
    ;;
  run)
    cargo run -p BackendSrv --features component-test-auth -- -s
    ;;
  *)
    usage
    ;;
esac
