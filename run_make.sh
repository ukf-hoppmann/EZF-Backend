#!/bin/bash

#TODO adapt BACKEND_VERSION
BACKEND_VERSION="1.12.148"

#TODO adapt BASE_DIR
BASE_DIR=${EZFBACKEND_HOME}

#TODO adapt DEPLOYMENT_DIR
DEPLOYMENT_DIR=$BASE_DIR/deployment

#TODO adapt LOGIN_REQUIRED
LOGIN_REQUIRED_ENV=${EZFBACKEND_LOGIN_REQUIRED}
LOGIN_REQUIRED=login_required

#TODO adapt DOCKERIZATION
DOCKERIZATION_ENV=${EZFBACKEND_DOCKERIZED}
DOCKERIZATION=docker

#TODO adapt SWAGGER
SWAGGER_ENV=${EZFBACKEND_SWAGGERUI}
SWAGGER=swagger

if [[ $LOGIN_REQUIRED_ENV == 0 ]]; then
    LOGIN_REQUIRED=no_login_required
fi

if [[ $DOCKERIZATION_ENV == 0 ]]; then
    DOCKERIZATION=without_docker
fi

if [[ $SWAGGER_ENV == 0 ]]; then
    SWAGGER=noswagger
fi

rm -rf $DEPLOYMENT_DIR

$BASE_DIR/set_enviro.sh $BACKEND_VERSION $LOGIN_REQUIRED $DOCKERIZATION $SWAGGER
$BASE_DIR/make.sh build --release

rm -rf $BASE_DIR/target/debug
rm -rf $BASE_DIR/target/release/deps
rm -rf $BASE_DIR/target/release/build
rm -rf $BASE_DIR/target/release/examples
rm -rf $BASE_DIR/target/release/incremental

echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
echo "++               Initializing usergroups...            ++"
echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
# ./BackendSrv -g
cargo run --release -q -- -g    # create initial user groups from database

#echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
#echo "++               Creating system user...               ++"
#echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
#cargo run --release -q -- -u   # create system user

#caddy start --watch
#caddy stop

