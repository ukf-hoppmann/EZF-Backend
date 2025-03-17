#!/bin/bash

#cargo clean

if cargo "$@"; then
    echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
    echo "++          Running some post build steps ...          ++"
    echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
    mkdir $PWD/target/debug/Plugins > /dev/null 2>&1 &
    sleep 1
    mkdir $PWD/target/debug/Plugins/Database > /dev/null 2>&1 &
    sleep 1
    mkdir $PWD/target/release/Plugins > /dev/null 2>&1 &
    sleep 1
    mkdir $PWD/target/release/Plugins/Database > /dev/null 2>&1 &    
    
    mkdir $PWD/target/debug/Plugins/Database/MolgenDB > /dev/null 2>&1 &
    sleep 1
    mv $PWD/target/debug/libMolgenDB.dylib $PWD/target/debug/Plugins/Database/MolgenDB/.

    mkdir $PWD/target/debug/Plugins/Database/OnkoStar > /dev/null 2>&1 &
    sleep 1
    mv $PWD/target/debug/libOnkostar.dylib $PWD/target/debug/Plugins/Database/OnkoStar/.
fi
