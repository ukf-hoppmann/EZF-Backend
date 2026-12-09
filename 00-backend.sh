#!/bin/bash

DOCKER_DIR="${EZF_DOCKER_DIR:-../EZF-Docker}"

init_db() {
  (cd "$DOCKER_DIR" && docker compose -p ezf-dev --env-file config/db/db.env \
    --env-file config/setup/setup.env -f docker/setup/docker-compose.yml \
    -f docker/db/docker-compose.yml -f docker/db/docker-compose-db-init.yml up --no-deps dbinit)
}

usage() {
  echo "Usage: $0 load -d | -l"
  echo "       $0 run"
  echo "       $0 reloaddb"
  echo "  load -d  Daten über Docker laden"
  echo "  load -l  Daten lokal laden"
  echo "  run      Server lokal starten (component-test-auth)"
  echo "  reloaddb DB leeren (dbinit) und danach lokal befüllen"
  echo "  (EZF_DOCKER_DIR überschreibt den Pfad zu EZF-Docker, Default: ../EZF-Docker)"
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
  reloaddb)
    init_db && ./02-ezf-backend.sh raw -u -d -i docs/TestCases
    ;;
  *)
    usage
    ;;
esac
