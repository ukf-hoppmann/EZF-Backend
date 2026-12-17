#!/bin/bash

DOCKER_DIR="${EZF_DOCKER_DIR:-../EZF-Docker}"

init_db() {
  (cd "$DOCKER_DIR" && docker compose -p ezf-dev --env-file config/db/db.env \
    --env-file config/setup/setup.env -f docker/setup/docker-compose.yml \
    -f docker/db/docker-compose.yml -f docker/db/docker-compose-db-init.yml up --no-deps dbinit)
}

SEED_MOLGEN="${EZF_SEED_MOLGEN:-../EZF-Backend_Plugins/EZF-VariantFilter/tests/fixtures/molgen/seed_molgen.py}"

seed_genetic() {
  local seed=(python3 "$SEED_MOLGEN" add)
  # Überlappende Varianten zwischen Patienten (Defaults des Skripts: 0.05 / 0.3 / 20000)
  local random=(--random 5000)
  [[ -n "$EZF_SEED_SHARE_FIXED" ]] && random+=(--share-fixed "$EZF_SEED_SHARE_FIXED")
  [[ -n "$EZF_SEED_SHARE_POOL" ]] && random+=(--share-pool "$EZF_SEED_SHARE_POOL")
  [[ -n "$EZF_SEED_POOL_SIZE" ]] && random+=(--pool-size "$EZF_SEED_POOL_SIZE")
  # Familie 1: Sham Phoo (Index), Santa Claus (Vater), Laura Loop (Mutter) - nur fixe Varianten
  "${seed[@]}" --piz 05687261 --fixed moi:child_f &&
    "${seed[@]}" --piz 24122412 --fixed moi:father &&
    "${seed[@]}" --piz 00110011 --fixed moi:mother &&
  # Familie 2: James Bond (Index), Andrea Mustermensch (Mutter), Peter Parker (Vater) - fixe + 5k zufällige Varianten
    "${seed[@]}" --piz 00700700 --fixed moi:child_m "${random[@]}" &&
    "${seed[@]}" --piz 15312505 --fixed moi:mother "${random[@]}" &&
    "${seed[@]}" --piz 15653329 --fixed moi:father "${random[@]}"
}

load_local() {
  ./02-ezf-backend.sh raw -u -d -i docs/TestCases && seed_genetic
}

build() {
  local profile="$1"
  if [[ "$profile" == "release" ]]; then
    ./run_make.sh || return 1
  else
    ./run_make_dev.sh || return 1
  fi
}

usage() {
  echo "Usage: $0 load -d | -l"
  echo "       $0 run"
  echo "       $0 reloaddb"
  echo "       $0 make -dev | -prod"
  echo "  load -d  Daten über Docker laden"
  echo "  load -l  Daten lokal laden (inkl. genetische Daten)"
  echo "  run      Server lokal starten (component-test-auth)"
  echo "  make -dev|-prod  Backend bauen; VariantFilter-Konfiguration wird aus dem Plugin-Repository nach deployment/<profil>/plugins/_configuration/VariantFilter/ deployt"
  echo "  reloaddb DB leeren (dbinit) und danach lokal befüllen"
  echo "  (EZF_SEED_SHARE_FIXED, EZF_SEED_SHARE_POOL, EZF_SEED_POOL_SIZE steuern die Überlappung der zufälligen Varianten, Defaults des Seed-Skripts)"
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
        load_local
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
    init_db && load_local
    ;;
  make)
    case "$2" in
      -dev) build debug ;;
      -prod) build release ;;
      *) usage ;;
    esac
    ;;
  *)
    usage
    ;;
esac
