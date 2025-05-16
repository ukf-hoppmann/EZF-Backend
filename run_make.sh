#!/bin/bash

#TODO adapt BASE_DIR
BASE_DIR=${EZFBACKEND_HOME}

#TODO adapt DEPLOYMENT_DIR
DEPLOYMENT_DIR=$BASE_DIR/deployment

rm -rf $DEPLOYMENT_DIR

touch $BASE_DIR/Cargo.toml
touch $BASE_DIR/Main/Cargo.toml

$BASE_DIR/make.sh build
$BASE_DIR/make.sh build --release

#caddy start --watch
#caddy stop

