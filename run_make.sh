#!/bin/bash

#TODO adapt BACKEND_VERSION
BACKEND_VERSION=1.4.39

#TODO adapt BASE_DIR
BASE_DIR=${EZFBACKEND_HOME}

#TODO adapt DEPLOYMENT_DIR
DEPLOYMENT_DIR=$BASE_DIR/deployment

rm -rf $DEPLOYMENT_DIR
rm -rf $BASE_DIR/target/debug

$BASE_DIR/set_version.sh $BACKEND_VERSION
$BASE_DIR/make.sh build --release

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

