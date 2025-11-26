#!/bin/bash


FLAG=true

while getopts "c" opt; do
    case $opt in
        c)
            cargo=true
            ;;
        *)
            echo "Usage: $0 [-c] -> do not use \"-c\" outside of docker"
            exit 1
            ;;
    esac
done

shift $((OPTIND -1))



if [ -n "$cargo" ]; then
    echo "Loading data into the remote backend..."
    /usr/local/cargo/bin/cargo run --release -q -- -u -d -l docs/TestCases
else
    echo "Running docker exec to load data into the local backend..."
    docker exec ezf-local-backend-1 bash ./00-load_data.sh -c
fi

# docker exec ezf-local-backend-1 bash ./00-load_data.sh
# /usr/local/cargo/bin/cargo run --release -q -- -u -d -l docs/TestCases
