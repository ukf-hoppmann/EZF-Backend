#!/usr/bin/env bash

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"

# TODO: adapt BASE_DIR
BASE_DIR=${EZFBACKEND_HOME:-$SCRIPT_DIR}

# Check that a path is the work tree of the submodule itself. A plain
# `git rev-parse` is insufficient here: an uninitialized, empty submodule
# directory can otherwise resolve to the parent repository.
is_initialized_submodule() {
    local submodule_dir="$1"
    local expected_top actual_top

    [[ -e "$submodule_dir/.git" ]] || return 1
    actual_top=$(git -C "$submodule_dir" rev-parse --show-toplevel 2>/dev/null) || return 1
    expected_top=$(cd "$submodule_dir" 2>/dev/null && pwd -P) || return 1
    actual_top=$(cd "$actual_top" 2>/dev/null && pwd -P) || return 1
    [[ "$actual_top" == "$expected_top" ]]
}

# Update one repository's direct submodules and then process those submodules
# recursively. Existing submodules are never reset to the gitlink recorded by
# the superproject: the configured remote branch is the source of truth.
update_submodules_recursive() {
    local superproject="$1"
    local inherited_branch="${2:-}"
    local gitmodules_file="$superproject/.gitmodules"
    local entry key name path submodule_dir
    local branch remote head_ref target_ref current_sha remote_sha

    if [[ ! -f "$gitmodules_file" ]]; then
        return 0
    fi

    echo "Synchronizing submodule URLs in: $superproject"
    if ! git -C "$superproject" submodule sync; then
        echo "Error: Could not synchronize submodule URLs in '$superproject'." >&2
        return 1
    fi

    # Do not run `git submodule update --init` on already initialized
    # submodules: it checks out the superproject's pinned gitlink and would
    # undo a previously merged remote-branch commit. Missing submodules are
    # initialized directly from their configured remote branch instead.
    git -C "$superproject" submodule init || {
        echo "Error: Could not register submodule URLs in '$superproject'." >&2
        return 1
    }

    # `git config -z --get-regexp` emits KEY<newline>VALUE<NUL>, preserving
    # spaces in submodule names and paths.
    while IFS= read -r -d '' entry; do
        key=${entry%%$'\n'*}
        path=${entry#*$'\n'}
        name=${key#submodule.}
        name=${name%.path}
        submodule_dir="$superproject/$path"

        # Determine which remote branch is authoritative for this submodule.
        branch=$(git -C "$superproject" config -f "$gitmodules_file" --get "submodule.$name.branch" 2>/dev/null || true)
        if [[ "$branch" == "." ]]; then
            # branch='.' means follow the superproject's current branch.
            branch=$(git -C "$superproject" symbolic-ref --quiet --short HEAD || true)
            if [[ -z "$branch" ]]; then
                branch="$inherited_branch"
            fi
            if [[ -z "$branch" ]]; then
                echo "Error: Submodule '$name' uses branch='.' but no superproject branch could be determined." >&2
                return 1
            fi
        fi

        # Initialize only when the submodule has no Git work tree yet.
        if ! is_initialized_submodule "$submodule_dir"; then
            echo "Initializing submodule '$name' from its remote branch${branch:+ '$branch'}..."
            if ! git -C "$superproject" submodule update --init --remote --merge -- "$path"; then
                echo "Error: Could not initialize submodule '$name' from its remote branch." >&2
                return 1
            fi
        fi

        if ! is_initialized_submodule "$submodule_dir"; then
            echo "Error: Submodule '$name' at '$submodule_dir' is not initialized as its own Git work tree." >&2
            return 1
        fi

        # Prefer the remote configured for the selected local branch. A
        # detached submodule checkout normally has no branch config, so use
        # origin (or the first configured remote) in that case.
        if [[ -n "$branch" ]]; then
            remote=$(git -C "$submodule_dir" config --get "branch.$branch.remote" 2>/dev/null || true)
        else
            remote=""
        fi
        if [[ -z "$remote" || "$remote" == "." ]]; then
            remote=origin
        fi
        if ! git -C "$submodule_dir" remote get-url "$remote" >/dev/null 2>&1; then
            remote=$(git -C "$submodule_dir" remote | head -n 1)
        fi
        if [[ -z "$remote" ]]; then
            echo "Error: Submodule '$name' has no configured Git remote." >&2
            return 1
        fi

        # Without an explicit branch, follow the selected remote's HEAD.
        if [[ -z "$branch" ]]; then
            head_ref=$(git -C "$submodule_dir" ls-remote --symref "$remote" HEAD 2>/dev/null \
                | awk '$1 == "ref:" && $3 == "HEAD" { print $2; exit }')
            if [[ "$head_ref" != refs/heads/* ]]; then
                echo "Error: Could not determine the default branch of remote '$remote' for submodule '$name'. Configure submodule.$name.branch in .gitmodules." >&2
                return 1
            fi
            branch=${head_ref#refs/heads/}
        fi

        target_ref="refs/remotes/$remote/$branch"
        current_sha=$(git -C "$submodule_dir" rev-parse HEAD) || return 1
        remote_sha=$(git -C "$submodule_dir" ls-remote "$remote" "refs/heads/$branch" \
            | awk -v ref="refs/heads/$branch" '$2 == ref { print $1; exit }')
        if [[ -z "$remote_sha" ]]; then
            echo "Error: Remote branch '$branch' was not found for submodule '$name' on '$remote'." >&2
            return 1
        fi

        # No fetch/merge when the current checkout already equals the remote
        # branch tip. Otherwise fetch the exact branch and inspect ancestry.
        if [[ "$current_sha" == "$remote_sha" ]]; then
            echo "Submodule '$name' is already at '$remote/$branch'; merge skipped."
        else
            if ! git -C "$submodule_dir" fetch --quiet "$remote" "+refs/heads/$branch:$target_ref"; then
                echo "Error: Fetch failed for submodule '$name' ($remote/$branch)." >&2
                return 1
            fi

            if git -C "$submodule_dir" merge-base --is-ancestor "$target_ref" HEAD; then
                echo "Submodule '$name' already contains '$remote/$branch'; merge skipped."
            else
                if [[ -n "$(git -C "$submodule_dir" status --porcelain)" ]]; then
                    echo "Error: Submodule '$name' has local working-tree changes. Refusing to merge '$remote/$branch'." >&2
                    return 1
                fi

                echo "Remote changes detected for submodule '$name'; merging '$remote/$branch'."
                if ! git -C "$submodule_dir" merge --no-edit "$target_ref"; then
                    echo "Error: Merge from '$remote/$branch' failed for submodule '$name'. Resolve the merge before continuing." >&2
                    return 1
                fi
            fi
        fi

        # Process nested submodules using their own .gitmodules remote-branch
        # configuration. Never reset them to the parent repository's gitlinks.
        if ! update_submodules_recursive "$submodule_dir" "$branch"; then
            return 1
        fi
    done < <(git -C "$superproject" config -z -f "$gitmodules_file" --get-regexp '^submodule\..*\.path$' 2>/dev/null || true)

    return 0
}

if [[ "${1:-}" == "--docker-submodules" ]]; then
    if [[ "$#" -ne 1 ]]; then
        echo "Usage: $0 --docker-submodules" >&2
        exit 2
    fi

    if ! git -C "$SCRIPT_DIR" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
        echo "Error: $SCRIPT_DIR is not inside a Git working tree." >&2
        exit 1
    fi

    echo "Synchronizing and initializing backend Git submodules..."
    echo "Submodules are updated from their configured remote branches; the superproject gitlinks are not used to reset initialized submodules."
    echo "A merge is performed only when the remote branch contains commits not already present locally."

    if ! update_submodules_recursive "$SCRIPT_DIR"; then
        exit 1
    fi

    echo "Submodule synchronization/update completed."
    exit 0
fi

# TODO: adapt DEPLOYMENT_DIR
DEPLOYMENT_DIR=$BASE_DIR/deployment

# TODO: adapt ending of shared library files
SHARED_LIB=${EZFBACKEND_SHAREDLIBS}

# Deploy plugin-owned configuration into the reserved per-plugin configuration area.
# The plugin repository owns the source file; the backend only copies it as a deployment artefact.
deploy_variant_filter_configuration() {
    local profile="$1"
    local source="$BASE_DIR/Plugins/VariantFilter/config/config.json"
    local destination="$DEPLOYMENT_DIR/$profile/plugins/_configuration/VariantFilter/config.json"

    if [[ ! -f "$source" ]]; then
        echo "Error: VariantFilter configuration source is missing: $source" >&2
        return 1
    fi

    mkdir -p "$(dirname "$destination")" || return 1
    cp "$source" "$destination" || return 1
    echo "Deployed VariantFilter configuration to: $destination"
}

# cargo clean
if cargo "$@"; then
    mkdir -p "$DEPLOYMENT_DIR"
    cp "$PWD/Config/config.json" "$DEPLOYMENT_DIR/."

    if [[ "$#" -ne 2 ]]; then
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
        echo "++      Running some post build steps for debug...     ++"
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"

        mkdir -p "$DEPLOYMENT_DIR/debug/plugins/database/MolgenDB"

        cp "$PWD/Plugins/Database/MolgenDB/config.json" "$DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/."
        cp "$PWD/Plugins/Database/MolgenDB/database.ini" "$DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/."

        mv "$PWD/target/debug/libMolgenDB.$SHARED_LIB" "$DEPLOYMENT_DIR/debug/plugins/database/MolgenDB/."
        mv "$PWD/target/debug/libProcessTracker.$SHARED_LIB" "$DEPLOYMENT_DIR/debug/plugins/."
        mv "$PWD/target/debug/libVariantFilter.$SHARED_LIB" "$DEPLOYMENT_DIR/debug/plugins/."
        mv "$PWD/target/debug/libPatientMaster.$SHARED_LIB" "$DEPLOYMENT_DIR/debug/plugins/."
        deploy_variant_filter_configuration debug || exit 1
    elif [[ "$#" -ne 3 ]]; then
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"
        echo "++     Running some post build steps for release...    ++"
        echo "+++++++++++++++++++++++++++++++++++++++++++++++++++++++++"

        mkdir -p "$DEPLOYMENT_DIR/release/plugins/database/MolgenDB"

        cp "$PWD/Plugins/Database/MolgenDB/config.json" "$DEPLOYMENT_DIR/release/plugins/database/MolgenDB/."
        cp "$PWD/Plugins/Database/MolgenDB/database.ini" "$DEPLOYMENT_DIR/release/plugins/database/MolgenDB/."

        mv "$PWD/target/release/libMolgenDB.$SHARED_LIB" "$DEPLOYMENT_DIR/release/plugins/database/MolgenDB/."
        mv "$PWD/target/release/libProcessTracker.$SHARED_LIB" "$DEPLOYMENT_DIR/release/plugins/."
        mv "$PWD/target/release/libVariantFilter.$SHARED_LIB" "$DEPLOYMENT_DIR/release/plugins/."
        mv "$PWD/target/release/libPatientMaster.$SHARED_LIB" "$DEPLOYMENT_DIR/release/plugins/."
        deploy_variant_filter_configuration release || exit 1
    fi
fi
