#!/bin/bash

#TODO adapt BASE_DIR
BASE_DIR=${EZFBACKEND_HOME}

#TODO adapt DEPLOYMENT_DIR
DEPLOYMENT_DIR=$BASE_DIR/deployment

#TODO adapt ending og shared library files
SHARED_LIB=${EZFBACKEND_SHAREDLIBS}

#cargo clean
if cargo "$@"; then
    mkdir $DEPLOYMENT_DIR > /dev/null 2>&1 &
    sleep 0.1
    cp $PWD/Config/config.json $DEPLOYMENT_DIR/.

    if [ "$#" -ne 2 ]; then
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
        echo "++      Running some post build steps for debug...     ++"
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"

        if ! cargo build --package VariantFilter --features dynamic_plugin; then
            exit 1
        fi
    
        mkdir $DEPLOYMENT_DIR/debug > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/debug/plugins > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/debug/plugins/database > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/debug/plugins/database/Onkostar > /dev/null 2>&1 &  
        sleep 0.1

        cp $PWD/Plugins/Database/MolgenDB/config.json $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/.
        cp $PWD/Plugins/Database/MolgenDB/database.ini $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/.
        cp $PWD/Plugins/Database/Onkostar/config.json $DEPLOYMENT_DIR/debug/plugins/database/Onkostar/.
        cp $PWD/Plugins/Database/Onkostar/database.ini $DEPLOYMENT_DIR/debug/plugins/database/Onkostar/.

        mv $PWD/target/debug/libMolgenDB.$SHARED_LIB $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/.        
        mv $PWD/target/debug/libOnkostar.$SHARED_LIB $DEPLOYMENT_DIR/debug/plugins/database/Onkostar/.
        mv $PWD/target/debug/libProcessTracker.$SHARED_LIB $DEPLOYMENT_DIR/debug/plugins/.
        mv $PWD/target/debug/libPanels.$SHARED_LIB $DEPLOYMENT_DIR/debug/plugins/.
        mv $PWD/target/debug/libVariantFilter.$SHARED_LIB $DEPLOYMENT_DIR/debug/plugins/.
    elif [ "$#" -ne 3 ]; then
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
        echo "++     Running some post build steps for release...    ++"
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"

        if ! cargo build --release --package VariantFilter --features dynamic_plugin; then
            exit 1
        fi

        mkdir $DEPLOYMENT_DIR/release > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/release/plugins > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/release/plugins/database > /dev/null 2>&1 &
        sleep 0.1 
        mkdir $DEPLOYMENT_DIR/release/plugins/database/MolgenDB > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/release/plugins/database/Onkostar > /dev/null 2>&1 &      
        sleep 0.1
        
        cp $PWD/Plugins/Database/MolgenDB/config.json $DEPLOYMENT_DIR/release/plugins/database/MolgenDB/.
        cp $PWD/Plugins/Database/MolgenDB/database.ini $DEPLOYMENT_DIR/release/plugins/database/MolgenDB/.
        cp $PWD/Plugins/Database/Onkostar/config.json $DEPLOYMENT_DIR/release/plugins/database/Onkostar/.
        cp $PWD/Plugins/Database/Onkostar/database.ini $DEPLOYMENT_DIR/release/plugins/database/Onkostar/.

        mv $PWD/target/release/libMolgenDB.$SHARED_LIB $DEPLOYMENT_DIR/release/plugins/database/MolgenDB/.        
        mv $PWD/target/release/libOnkostar.$SHARED_LIB $DEPLOYMENT_DIR/release/plugins/database/Onkostar/.
        mv $PWD/target/release/libProcessTracker.$SHARED_LIB $DEPLOYMENT_DIR/release/plugins/.
        mv $PWD/target/release/libPanels.$SHARED_LIB $DEPLOYMENT_DIR/release/plugins/.
        mv $PWD/target/release/libVariantFilter.$SHARED_LIB $DEPLOYMENT_DIR/release/plugins/.

    fi
fi
