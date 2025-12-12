#!/bin/bash

#TODO adapt BACKEND_VERSION
BACKEND_VERSION=1.7.102

#TODO adapt BASE_DIR
BASE_DIR=${EZFBACKEND_HOME}

#TODO adapt DEPLOYMENT_DIR
DEPLOYMENT_DIR=$BASE_DIR/deployment

rm -rf $DEPLOYMENT_DIR

$BASE_DIR/set_version.sh $BACKEND_VERSION
$BASE_DIR/make.sh build --release

rm -rf $BASE_DIR/target/debug
rm -rf $BASE_DIR/target/release/deps
rm -rf $BASE_DIR/target/release/build
rm -rf $BASE_DIR/target/release/examples
rm -rf $BASE_DIR/target/release/incremental

echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
echo "++               Initializing usergroups...            ++"
echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
cargo run --release -q -- -g    # create initial user groups from database

#echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
#echo "++               Creating system user...               ++"
#echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
#cargo run --release -q -- -u   # create system user

#caddy start --watch
#caddy stop

