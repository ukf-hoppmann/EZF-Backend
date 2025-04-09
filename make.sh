#!/bin/bash

#TODO adapt BASE_DIR
BASE_DIR=${EZFBACKEND_HOME}

#TODO adapt DEPLOYMENT_DIR
DEPLOYMENT_DIR=$BASE_DIR/deployment

#cargo clean
if cargo "$@"; then
    mkdir $DEPLOYMENT_DIR > /dev/null 2>&1 &
    sleep 0.1
    cp $PWD/Config/config.json $DEPLOYMENT_DIR/.

    if [ "$#" -ne 2 ]; then
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
        echo "++      Running some post build steps for debug...     ++"
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
    
        mkdir $DEPLOYMENT_DIR/debug > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/debug/plugins > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/debug/plugins/database > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/debug/plugins/database/OnkoStar > /dev/null 2>&1 &  
        sleep 0.1

        cp $PWD/Plugins/Database/MolgenDB/config.json $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/.
        cp $PWD/Plugins/Database/MolgenDB/database.ini $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/.
        cp $PWD/Plugins/Database/OnkoStar/config.json $DEPLOYMENT_DIR/debug/plugins/database/OnkoStar/.
        cp $PWD/Plugins/Database/OnkoStar/database.ini $DEPLOYMENT_DIR/debug/plugins/database/OnkoStar/.

        mv $PWD/target/debug/libMolgenDB.dylib $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/.        
        mv $PWD/target/debug/libOnkostar.dylib $DEPLOYMENT_DIR/debug/plugins/database/OnkoStar/.
        mv $PWD/target/debug/libProcessTracker.dylib $DEPLOYMENT_DIR/debug/plugins/.
        mv $PWD/target/debug/libPanels.dylib $DEPLOYMENT_DIR/debug/plugins/.
    elif [ "$#" -ne 3 ]; then
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
        echo "++     Running some post build steps for release...    ++"
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"

        mkdir $DEPLOYMENT_DIR/release > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/release/plugins > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/release/plugins/database > /dev/null 2>&1 &
        sleep 0.1 
        mkdir $DEPLOYMENT_DIR/release/plugins/database/MolgenDB > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/release/plugins/database/OnkoStar > /dev/null 2>&1 &      
        sleep 0.1
        
        cp $PWD/Plugins/Database/MolgenDB/config.json $DEPLOYMENT_DIR/release/plugins/database/MolgenDB/.
        cp $PWD/Plugins/Database/MolgenDB/database.ini $DEPLOYMENT_DIR/release/plugins/database/MolgenDB/.
        cp $PWD/Plugins/Database/OnkoStar/config.json $DEPLOYMENT_DIR/release/plugins/database/OnkoStar/.
        cp $PWD/Plugins/Database/OnkoStar/database.ini $DEPLOYMENT_DIR/release/plugins/database/OnkoStar/.

        mv $PWD/target/release/libMolgenDB.dylib $DEPLOYMENT_DIR/release/plugins/database/MolgenDB/.        
        mv $PWD/target/release/libOnkostar.dylib $DEPLOYMENT_DIR/release/plugins/database/OnkoStar/.
        mv $PWD/target/release/libProcessTracker.dylib $DEPLOYMENT_DIR/release/plugins/.
        mv $PWD/target/release/libPanels.dylib $DEPLOYMENT_DIR/release/plugins/.

    fi
fi
