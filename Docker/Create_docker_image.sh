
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

    echo "  -b    Do not build the image. Assume it is already built."
    echo "  -e    Build environment (dev or prod). Default is 'dev'."
    echo "  -n    Do not tag the image as 'latest'"
    echo "  -u    GitHub username for GHCR login (required)"
    echo "  -t    GitHub token for GHCR login (required)"
    
    echo -e "\n"
    exit 1
}


IMAGE_NAME="et-backend"
LATEST=true
BUILD=true
LOGIN_FILE="Docker/ghcr.login"
BUILD_ENV="dev"

while getopts "e:bnu:t:f" opt; do
    case $opt in
        b)  BUILD=false ;;
        e)  
            case "$OPTARG" in
                dev|test)
                    BUILD_ENV="$OPTARG"
                    ;;
                *)
                    echo "Error: Invalid build environment '$OPTARG'. Must be one of: dev or test."
                    usage
                    ;;
            esac
            ;;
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
    run_and_check \
    docker \
    buildx \
    build \
    --platform linux/amd64 \
    . \
    -f Docker/DOCKERFILE \
    -t ${IMAGE_NAME}:local
    return 0
}




retag_image() {
    local version="$1"

    retag() {
        tag=$1
        echo "Retagging image with the tag: $tag"
        local BUILD_NAME=ghcr.io/ukf-hoppmann/${IMAGE_NAME}:$tag
        BUILDS_TO_PUSH+=($BUILD_NAME)
        run_and_check docker tag ${IMAGE_NAME}:local $BUILD_NAME

        return 0
    }

    run_and_check retag $version
    run_and_check retag dev
    
    
    if [ "$BUILD_ENV" = "test" ]; then
        echo "Retagging image as stable"
        run_and_check retag stable
    fi

    return 0
}




get_cur_version() {
    local version
    version=$(grep -E '^version = ' Cargo.toml | head -n 1 | cut -d '"' -f 2)
    echo "$version"
}



push_to_ghcr() {
    echo "Pushing image with the tag: '$1' to GitHub Container Registry."
    run_and_check docker push ghcr.io/ukf-hoppmann/${IMAGE_NAME}:$1
    if [ "$LATEST" = true ]; then
        echo "Pushing image with the tag: 'latest' to GitHub Container Registry."
        run_and_check docker push ghcr.io/ukf-hoppmann/${IMAGE_NAME}:latest
    fi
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
if [ "$BUILD" = true ]; then
    echo "🚧 Building Docker image: $IMAGE_NAME"
    build_image
else
    echo "🚧 Skipping Docker image build as per user request."
fi
VERSION=$(get_cur_version)
echo "🏷️  Current version from Cargo.toml: $VERSION"
retag_image "$VERSION"
login_to_ghcr
push_to_ghcr "$VERSION"

echo "✅ Docker image creation and push completed successfully."