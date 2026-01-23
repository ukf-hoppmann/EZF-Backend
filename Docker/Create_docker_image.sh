
#!/bin/bash


full_description() {
    echo "Builds the EZF backend Docker image and handles tagging."
    echo "By default, the image is tagged as 'latest' and with the"
    echo "version from Cargo.toml unless -n is specified."
}
usage() {
    echo -e "\n\n--------------------\n\n"
    full_description
    
    echo -e "\n"
    echo "Usage: $0 [-n]"#
    echo ""
    echo "Options:"

    echo "  -n    Do not tag the image as 'latest'"
    echo "  -u    GitHub username for GHCR login (required)"
    echo "  -t    GitHub token for GHCR login (required)"
    echo "  -g    Use the UKF-kohnke GitHub username for GHCR login"
    
    echo -e "\n"
    exit 1
}


LATEST=true
LOGIN_FILE="Docker/ghcr.login"


while getopts "nu:t:f" opt; do
    case $opt in
        n)  LATEST=false ;;
        u)  USERNAME="$OPTARG" ;;
        t)  GITHUB_TOKEN="$OPTARG" ;;
        *)  usage ;;
    esac
done



run_and_check() {
    "$@"
    local status=$?
    if [ $status -ne 0 ]; then
        echo "Error: Command failed: $*"
        exit $status
    fi
}


build_image() {
    run_and_check docker build . -f Docker/dockerfile_dev -t ezf-backend_dev:local
    return 0
}


retag_image() {
    local tag="$1"

    if [ "$LATEST" = true ]; then
        echo "Retagging image as latest"
        run_and_check docker tag ezf-backend_dev:local ghcr.io/ukf-hoppmann/ezf-backend_dev:latest
    fi

    echo "Retagging image with version: $tag"
    run_and_check docker tag ezf-backend_dev:local ghcr.io/ukf-hoppmann/ezf-backend_dev:"$tag"
    return 0
}




get_cur_version() {
    local version
    version=$(grep -E '^version = ' Cargo.toml | head -n 1 | cut -d '"' -f 2)
    echo "$version"
}

push_to_ghcr() {
    echo "Pushing images with the tags: ['$1', '$2'] to GitHub Container Registry "
    # run_and_check docker push ghcr.io/ukf-hoppmann/ezf-backend_dev:"$1"
    # run_and_check docker push ghcr.io/ukf-hoppmann/ezf-backend_dev:"$2"
    return 0
}



login_to_ghcr() {

    is_logged_in_ghcr() {
        docker system info 2>/dev/null | grep -q "ghcr.io"
    }

    #### check for existing login ####
    if is_logged_in_ghcr; then
        echo "✅ Already loged in to GHCR. No token needed."
        return 0
    else 
        #### If not logged in, try to login ####
        echo "🔐 Not yet logged in. Try loggin in..."

    fi

    #### checking if login file exists ####
    if [ -f ${LOGIN_FILE} ]; then
        echo "🔐 Found existing login file. Using it for login..."
        source ${LOGIN_FILE}
    fi



    #### check for username and token ####
    if [ -z "$USERNAME" ]; then
        echo "❌ Error: GitHub username is required for GHCR login."
        usage
        exit 1
    else 
        echo "✅ Using GitHub username: $USERNAME"
    fi


    if [ -z "$GITHUB_TOKEN" ]; then
        echo "❌ GITHUB_TOKEN not provided."
        usage
        exit 1
    else 
        echo "✅ GITHUB_TOKEN is provided."
    fi


    echo "🔐 Login bei GHCR als $USERNAME"
    echo "$GITHUB_TOKEN" | docker login ghcr.io -u "$USERNAME" --password-stdin
}



#### The main script starts here ####
build_image
retag_image $(get_cur_version)
login_to_ghcr
push_to_ghcr $(get_cur_version) latest



# docker build . -f Docker/dockerfile_dev -t ezf-backend_dev:latest
# docker run -d --name ezf-backend ezf-backend_dev
# docker exec -it ezf-backend bash

# echo "<DEIN_PAT>" | docker login ghcr.io -u <dein-github-user> --password-stdin
# docker build . -f Docker/dockerfile_dev -t ezf-backend_dev:local
# docker tag ezf-backend_dev:local ghcr.io/ukf-hoppmann/ezf-backend_dev:latest
# docker tag ezf-backend_dev:local ghcr.io/ukf-hoppmann/ezf-backend_dev:1.4.2
