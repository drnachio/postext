#!/bin/sh
# Run from the repository root after building both 1.x modes, Bun and
# postext-native. The fonts are an existing, verified offline cache.
set -eu
dest=${1:?new result directory}
native=${2:?absolute path to postext-native}
fonts=${3:?directory holding the two family subdirectories}
file=apps/web/public/docs-examples/our-world-before.postext
mkdir "$dest"
mkdir "$dest/fonts"
for family in nunito fredoka
do
  for path in "$fonts/$family/"*.ttf
  do
    cp "$path" "$dest/fonts/$family-${path##*/}"
  done
done
export POSTEXT_CACHE_DIR="$dest/cache" POSTEXT_THREADS=1
for mode in wasm native rust
do
  mkdir "$dest/$mode"
  export POSTEXT_ENGINE="$mode"
  for pair in pdf-book html-book epub-flow epub-fixed
  do
    fmt=${pair%-*}
    name=${pair#*-}
    stem="$dest/$mode/$name.$fmt"
    set -- "$fmt" "$file" --offline --json --font-dir "$dest/fonts" -o "$stem"
    case "$pair" in
      epub-flow) set -- "$@" --layout reflowable ;;
      epub-fixed) set -- "$@" --layout fixed ;;
    esac
    if [ "$mode" = rust ]
    then
      PATH="" "$native" "$@" > "$stem.json"
    else
      packages/postext-cli/node_modules/.bin/bun packages/postext-cli/src/main.ts "$@" > "$stem.json"
    fi
  done
done
