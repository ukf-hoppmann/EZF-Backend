#!/bin/bash

echo "Running docker exec to load data into the local backend..."
#docker exec ezf-dev-backend-1 bash ./00-load_data.sh -c
docker exec ezf-dev-backend-1 bash ./02-ezf-backend.sh raw -u -d -i docs/TestCases
