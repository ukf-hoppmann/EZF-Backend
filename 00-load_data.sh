#!/bin/bash

while getopts "c" opt; do
    case $opt in
        c)
            docker=true
            ;;
        *)
            echo "Usage: $0 [-c] -> do not use \"-c\" outside of docker"
            exit 1
            ;;
    esac
done

shift $((OPTIND -1))



if [ -n "$docker" ]; then
    echo "Loading data into the remote backend..."
    ${EZFBACKEND_HOME}/02-ezf-backend.sh raw -u -d -i docs/TestCases
else
    echo "Running docker exec to load data into the local backend..."
    docker exec ezf-dev-backend-1 bash ./00-load_data.sh -c
fi
