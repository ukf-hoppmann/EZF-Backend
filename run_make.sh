#!/bin/bash

#TODO adapt BACKEND_VERSION
BACKEND_VERSION="3.5.0"

#TODO adapt BASE_DIR
BASE_DIR=${EZFBACKEND_HOME}

#TODO adapt DEPLOYMENT_DIR
DEPLOYMENT_DIR=$BASE_DIR/deployment

#TODO adapt LOGIN_REQUIRED
#LOGIN_REQUIRED_ENV=${EZFBACKEND_LOGIN_REQUIRED}
LOGIN_REQUIRED=login_required

#TODO adapt SWAGGER
SWAGGER_ENV=${EZFBACKEND_SWAGGERUI}
SWAGGER=swagger

# if [[ $LOGIN_REQUIRED_ENV == 0 ]]; then
#     LOGIN_REQUIRED=no_login_required
# fi

if [[ $SWAGGER_ENV == 0 ]]; then
    SWAGGER=noswagger
fi

rm -rf $DEPLOYMENT_DIR

$BASE_DIR/set_enviro.sh $BACKEND_VERSION $LOGIN_REQUIRED $SWAGGER
$BASE_DIR/02-ezf-backend.sh init
$BASE_DIR/make.sh build --release

rm -rf $BASE_DIR/target/debug
rm -rf $BASE_DIR/target/release/deps
rm -rf $BASE_DIR/target/release/build
rm -rf $BASE_DIR/target/release/examples
rm -rf $BASE_DIR/target/release/incremental

#echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
#echo "++               Creating system user...               ++"
#echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
#cargo run --release -q -- -u   # create system user

#caddy start --watch
#caddy stop

