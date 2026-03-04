#!/bin/bash


show_help() {
    echo "Usage: $0 -b <originBranch> -v <versionUpdate>"
    echo ""
    echo "Options:"
    echo "  -b <originBranch>   Specify the origin branch to merge from (optional)"
    echo "  -v <versionUpdate>  Specify the version update type: major, minor, patch, deploy (required if -b is set)"
    echo "  -m <commitMessage>  Specify a custom commit message (optional)"
    # echo "  -d                  Build as deploymnet: without version update or merge (optional)"
    echo "  -c                  Build Docker container after test building (optional)"
    echo "  -h                  Show this help message"
    echo "Examples:"
    echo "  $0 -b develop -v minor   # Merge 'develop' branch and update version to minor"
    echo "  $0 -v patch              # Update version to patch without merging"
    echo "  $0 -b feature-branch -v major -m 'Release: major update'   # Merge 'feature-branch', update version to major, with custom commit message"

    exit 1
}


while getopts "b:v:h:m:dc" opt; do
    case $opt in
        b)
            originBranch="$OPTARG"
            ;;
        v)
            versionUpdate="$OPTARG"
            ;;
        m)
            commitMessage="$OPTARG"
            ;;
        # d)
        #     deployOnly=true
        #     versionUpdate="deploy"
        #     ;;
        c)
            buildContainer=true
            ;;
        h|*)
            show_help
            ;;
    esac
done
shift $((OPTIND -1))

# Make -v (versionUpdate) option mandatory
if [ -z "$versionUpdate" ]; then
    echo "ERROR:"
    echo "The -v <versionUpdate> option is required."
    show_help
    exit 1
fi


currentVersion=$(grep -E '^BACKEND_VERSION=' run_make.sh | cut -d'=' -f2 | tr -d '"')

#### print chosen options
echo ""
echo "#####################################"
echo "Chosen options:"
echo -e "Current Version: \033[32m$currentVersion\033[0m"
echo -e "Origin Branch: \033[32m$originBranch\033[0m"
echo -e "Version Update: \033[32m$versionUpdate\033[0m"
echo -e "Commit Message: \033[32m$commitMessage\033[0m"
echo -e "Build Docker Container: \033[32m$buildContainer\033[0m"
echo "#####################################"



############################################
######## Check if options are valid ########
############################################

#### check if branch option exists
if [ -n "$originBranch" ]; then

    if [ -z "$versionUpdate" ]; then
        echo "ERROR:"
        echo "If branch option is chosen, versionUpdate option is also required."
        exit 1
    fi


    if ! git show-ref --verify --quiet refs/heads/"$originBranch"; then
        echo "ERROR:"
        echo "Branch '$originBranch' does not exist."
        exit 1
    fi
fi


#### version update selection
if [ -n "$versionUpdate" ]; then

    options=('major' 'minor' 'patch' 'deploy')
    valid=false
    for opt in "${options[@]}"
    do
        if [[ ${versionUpdate} == ${opt} ]]
        then
            valid=true
        fi
    done

    if ! $valid
    then
        echo -e "ERROR:"
        echo "No valid option chosen"
        echo "Valid options are: ${options[*]}"
        exit 1
    fi
fi




##################################
######## Define functions ########
##################################

run_build_container() {
    echo -e "\n#### Building Docker container"

    branchName=$(git branch --show-current )
    echo -e "Current branch: \033[32m$branchName\033[0m"

    case "$branchName" in
        development)
            echo "Building container for development branch"
            # Add development-specific build commands here
            bash Docker/Create_docker_image.sh -e test
            ;;
        main)
            echo "Building container for master branch"
            # Add master-specific build commands here
            bash Docker/Create_docker_image.sh -e prod
            ;;
        *)
            echo "Building container for branch: $branchName"
            # Add generic build commands here
            bash Docker/Create_docker_image.sh -e dev
            ;;
    esac

    if [ $? -ne 0 ]; then
        return 1
    fi

    return 0
}

#######################
######## Git operations
run_commit() {
    echo -e "\n#### Committing changes"

    if [ -z "$commitMessage" ]; then
        commitMessage="Automated commit after merge and version update"
    fi

    git add . &&  git commit -am "$commitMessage"

    if [ $? -ne 0 ]; then
        return 1
    fi

    return 0
}


run_pull() {
    echo -e "\n#### Pulling latest changes from remote repository"
    git pull
    if [ $? -ne 0 ]; then
        return 1
    fi

    return 0
}


run_merge() {
    echo -e "\n#### Merging branch '$originBranch' into current branch"
    git merge "$originBranch" -m "Merging branch '$originBranch' into current branch"
    if [ $? -ne 0 ]; then
        return 1
    fi

    return 0
}



run_git_push() {
    echo -e "\n#### Pushing changes to remote repository"
    git push
    if [ $? -ne 0 ]; then
        return 1
    fi

    return 0
}



run_git_merge_to_original() {

    currentBranch=$(git branch | grep '*' | sed 's/\* //')

    echo -e "\n#### Merging back to original branch: $originBranch"

    git checkout "$originBranch"
    if [ $? -ne 0 ]; then
        return 1
    fi

    echo -e "\n#### Switched to branch: $originBranch"

    git merge "$currentBranch" -m "Merging back changes from '$currentBranch' to '$originBranch'"
    if [ $? -ne 0 ]; then
        return 1
    fi

    echo -e "\n#### Merged changes into branch: $originBranch"

    commitMessage="Automated commit after merging back from '$currentBranch'"
    git add . &&  git commit -am "$commitMessage"
    if [ $? -ne 0 ]; then
        return 1
    fi

    echo -e "$commitMessage"

    git checkout "$currentBranch"
    if [ $? -ne 0 ]; then
        return 1
    fi

    echo -e "\n#### Switched to branch: $currentBranch"

    return 0
}




#####################
######## Common steps
run_build() {
    echo -e "\n#### Running build script"
    # building 
    bash run_make.sh
    if [ $? -ne 0 ]; then
        return 1
    fi
    return 0
}



run_versionUpdate() {

    if [ ${versionUpdate} == "deploy" ]; then
        echo -e "\n#### No version update chosen. Just deploying."
        return 0
    fi
    echo "Updating the version number on ${versionUpdate}."

    if [ -z "$currentVersion" ]; then
        echo "Could not find current version. Make sure BACKEND_VERSION is set in run_make.sh"
        exit 1
    fi


    # Update version in run_make_dev.sh and run_make.sh
    for file in run_make.sh run_make_dev.sh; do
        if [ -f "$file" ]; then
            # Extract current version
            current_version=$(grep -E '^BACKEND_VERSION=' "$file" | cut -d'=' -f2 | tr -d '"')
            if [ -z "$current_version" ]; then
                echo "Could not find BACKEND_VERSION in $file"
                continue
            fi

            IFS='.' read -r major minor patch <<< "$current_version"

            case "$versionUpdate" in
                major)
                    major=$((major + 1))
                    minor=0
                    patch=0
                    ;;
                minor)
                    minor=$((minor + 1))
                    patch=0
                    ;;
                patch)
                    patch=$((patch + 1))
                    ;;
            esac

            new_version="${major}.${minor}.${patch}"

            # Replace the version in the file
            sed -i.bak "s/^BACKEND_VERSION=.*/BACKEND_VERSION=\"$new_version\"/" "$file" && rm -f "$file.bak"
            echo "Updated $file: BACKEND_VERSION=\"$new_version\""
        else
            echo "$file not found, skipping."
        fi
    done
    return 0
}


run_versionUpdate_rollback() {
    echo -e "\n#### Rolling back version update"

    # Update version in run_make_dev.sh and run_make.sh
    for file in run_make.sh run_make_dev.sh; do
        if [ -f "$file" ]; then
            # Replace version with current version in the file
            sed -i.bak "s/^BACKEND_VERSION=.*/BACKEND_VERSION=\"$currentVersion\"/" "$file" && rm -f "$file.bak"
            echo "Rolled back $file: BACKEND_VERSION=\"$currentVersion\""
        else
            echo "$file not found, skipping."
        fi
    done
    return 0
}




####################################################
######## Main logic based on chosen options ########
####################################################

#### pull to be on latest version before doing anything
if ! run_pull
then
    echo -e "\n"
    echo -e "#####################################"
    echo -e "#### Pull failed. Check for errors"
    exit 1
fi

#### merge if branch option is chosen
if [ -n "$originBranch" ]; then

    if ! run_merge
    then
        echo -e "\n"
        echo -e "#####################################"
        echo -e "#### Merge failed. Resolve conflicts and try again."
        exit 1
    fi
fi


#### update the version
if ! run_versionUpdate
then
    echo -e "\n"
    echo -e "#####################################"
    echo -e "#### Version update failed. Check for errors"
    exit 1
fi


#### build the project
# if build fails, roll back the version update to avoid inconsistencies
if ! run_build
then
    echo -e "\n"
    echo -e "#####################################"
    echo -e "#### Build failed. Check for errors"
    echo -e "Rolling back version update"
    run_versionUpdate_rollback
    exit 1
fi


#### commit and push changes
if ! run_commit
then
    echo -e "\n"
    echo -e "#####################################"
    echo -e "#### Commit failed. Check for errors"
    # run_versionUpdate_rollback
    exit 1
fi

if ! run_git_push
then
    echo -e "\n"
    echo -e "#####################################"
    echo -e "#### Git push failed. Check for errors"
    run_versionUpdate_rollback
    exit 1
fi



#### build the docker container 
if [ -n "$buildContainer" ]; then

    if ! run_build_container
    then
        echo -e "\n"
        echo -e "#####################################"
        echo -e "#### Building Docker container failed. Check for errors"
        exit 1
    fi

    echo -e "\n#### Docker container built successfully."

fi


echo -e "\n#### All steps completed successfully."