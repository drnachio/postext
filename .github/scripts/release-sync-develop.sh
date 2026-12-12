#!/usr/bin/env bash
# Merge the released main branch back into develop without ever blocking the
# rest of a release.
#
#   release-sync-develop.sh [<source-ref>]
#
# Run after release-push.sh has pushed main and its tags. At that point npm
# packages and main are already published: downstream jobs (CLI executables,
# GitHub Release, JSR, PyPI, crates.io, Homebrew/Scoop, Discord) must still
# run even if develop diverged while the release was in progress (#2001).
#
# - Clean merge → push develop.
# - Conflict only in generated showcase preset cache files
#   (`apps/web/public/presets/<book>/fingerprint.json` or `layouts.<locale>.json`)
#   → keep develop's newer preset files (`--ours`) and complete the merge so
#   the version bump still reaches develop.
# - Any other conflict → abort the merge cleanly, emit a warning and exit 1
#   (the workflow step runs with `continue-on-error: true`).
# - develop moved before the push → fetch, re-merge onto the new develop tip
#   and push again.
# - develop did not move → transient push refusal: wait and try again.
set -euo pipefail

source_ref=${1:-main}
upstream=refs/remotes/origin/develop
moves_left=10

# Seconds between tries when develop did not move
# shellcheck disable=SC2086
set -- ${RELEASE_SYNC_WAITS-15 30 60}

is_preset_cache() {
  case "$1" in
    apps/web/public/presets/*/fingerprint.json | apps/web/public/presets/*/layouts.*.json)
      # Ensure it is directly inside a single preset directory (no extra slashes)
      local rest=${1#apps/web/public/presets/}
      local book=${rest%%/*}
      local file=${rest#*/}
      [ -n "$book" ] && [ "$file" != "$rest" ] && [ "${file#*/}" = "$file" ]
      ;;
    *)
      return 1
      ;;
  esac
}

prepare_merge() {
  # -f discards any uncommitted tracked leftovers from earlier release steps
  # (e.g. a partial pagination run), just like release-push.sh's --autostash.
  git checkout -f -B develop "$upstream"

  if git merge-base --is-ancestor "$source_ref" HEAD; then
    echo "develop already contains $source_ref — nothing to sync"
    exit 0
  fi

  if git merge "$source_ref" --no-edit; then
    return 0
  fi

  local conflicted=()
  local non_preset=()
  local path
  while IFS= read -r path; do
    [ -n "$path" ] || continue
    conflicted+=("$path")
    if ! is_preset_cache "$path"; then
      non_preset+=("$path")
    fi
  done < <(git diff --name-only --diff-filter=U)

  if [ "${#conflicted[@]}" -gt 0 ] && [ "${#non_preset[@]}" -eq 0 ]; then
    echo "::notice::Keeping develop's showcase preset cache files while syncing $source_ref: ${conflicted[*]}"
    git checkout --ours -- "${conflicted[@]}"
    git add -- "${conflicted[@]}"
    git commit --no-edit
    return 0
  fi

  git merge --abort 2>/dev/null || true
  if [ "${#conflicted[@]}" -gt 0 ]; then
    echo "::warning::Could not sync $source_ref into develop automatically (conflicting files: ${conflicted[*]}). Merge main into develop manually; downstream release jobs continue."
  else
    echo "::warning::Could not merge $source_ref into develop automatically. Merge main into develop manually; downstream release jobs continue."
  fi
  exit 1
}

git fetch --no-tags origin "+refs/heads/develop:$upstream"
prepare_merge

while ! git push origin develop:refs/heads/develop; do
  before=$(git rev-parse "$upstream")
  if git fetch --no-tags origin "+refs/heads/develop:$upstream" &&
    [ "$(git rev-parse "$upstream")" != "$before" ]; then
    if [ "$moves_left" = 0 ]; then
      echo "::warning::develop keeps moving; giving up. Merge main into develop manually; downstream release jobs continue."
      exit 1
    fi
    moves_left=$((moves_left - 1))
    echo "::warning::develop moved to $(git rev-parse "$upstream"): re-merging $source_ref onto it"
    prepare_merge
    continue
  fi

  if [ "$#" = 0 ]; then
    echo "::warning::Push to develop refused and develop did not move. Merge main into develop manually; downstream release jobs continue."
    exit 1
  fi
  echo "::warning::Push to develop refused; trying again in $1 s"
  sleep "$1"
  shift
done
