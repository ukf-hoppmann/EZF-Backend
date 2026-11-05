#!/bin/bash

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

#TODO adapt BASE_DIR
BASE_DIR=${EZFBACKEND_HOME:-$SCRIPT_DIR}

if [[ "${1:-}" == "--docker-submodules" ]]; then
    if [[ "$#" -ne 1 ]]; then
        echo "Usage: $0 --docker-submodules" >&2
        exit 2
    fi

    if ! git -C "$SCRIPT_DIR" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
        echo "Error: $SCRIPT_DIR is not inside a Git working tree." >&2
        exit 1
    fi

    echo "Synchronizing and initializing all backend Git submodules (including nested submodules)..."

    if ! git -C "$SCRIPT_DIR" submodule sync --recursive; then
        echo "Error: Could not synchronize Git submodule URLs." >&2
        exit 1
    fi

    # Keep the revisions pinned by the backend repository for reproducible builds.
    if ! git -C "$SCRIPT_DIR" submodule update --init --recursive; then
        echo "Error: Could not initialize/update all Git submodules." >&2
        exit 1
    fi

    echo "All backend submodules are initialized at the revisions pinned by the backend repository:"
    git -C "$SCRIPT_DIR" submodule status --recursive
    exit 0
fi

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

        mkdir $DEPLOYMENT_DIR/debug > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/debug/plugins > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/debug/plugins/database > /dev/null 2>&1 &
        sleep 0.1
        mkdir $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB > /dev/null 2>&1 &
        sleep 0.1

        cp $PWD/Plugins/Database/MolgenDB/config.json $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/.
        cp $PWD/Plugins/Database/MolgenDB/database.ini $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/.

        mv $PWD/target/debug/libMolgenDB.$SHARED_LIB $DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/.        
        mv $PWD/target/debug/libProcessTracker.$SHARED_LIB $DEPLOYMENT_DIR/debug/plugins/.
        mv $PWD/target/debug/libVariantFilter.$SHARED_LIB $DEPLOYMENT_DIR/debug/plugins/.
        mv $PWD/target/debug/libPatientMaster.$SHARED_LIB $DEPLOYMENT_DIR/debug/plugins/.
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
        
        cp $PWD/Plugins/Database/MolgenDB/config.json $DEPLOYMENT_DIR/release/plugins/database/MolgenDB/.
        cp $PWD/Plugins/Database/MolgenDB/database.ini $DEPLOYMENT_DIR/release/plugins/database/MolgenDB/.

        mv $PWD/target/release/libMolgenDB.$SHARED_LIB $DEPLOYMENT_DIR/release/plugins/database/MolgenDB/.        
        mv $PWD/target/release/libProcessTracker.$SHARED_LIB $DEPLOYMENT_DIR/release/plugins/.
        mv $PWD/target/release/libVariantFilter.$SHARED_LIB $DEPLOYMENT_DIR/release/plugins/.
        mv $PWD/target/release/libPatientMaster.$SHARED_LIB $DEPLOYMENT_DIR/release/plugins/.

    fi
fi
