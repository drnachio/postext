#!/usr/bin/env bash
# Used on the Linux x64 build runners. The npm packages do not depend on
# Binaryen at runtime. A 1.x reference-only job does not need it either.
set -euo pipefail

if [[ ${1:-} == --if-native ]]; then
  major=$(node -p "require('./packages/postext/package.json').version.split('.')[0]")
  if (( major < 2 )); then exit 0; fi
fi

if command -v wasm-opt >/dev/null && command -v wasm-split >/dev/null &&
   [[ $(wasm-opt --version) == 'wasm-opt version 133' && $(wasm-split --version) == 'wasm-split version 133' ]]; then
  exit 0
fi

archive="$RUNNER_TEMP/binaryen-version_133-x86_64-linux.tar.gz"
curl --fail --location --silent --show-error --retry 3 -o "$archive" \
  https://github.com/WebAssembly/binaryen/releases/download/version_133/binaryen-version_133-x86_64-linux.tar.gz
printf '%s  %s\n' '2dc9c7813f5375db93d96ead4b78222fcc3e2677bbb832297af4797782a37489' "$archive" | sha256sum --check
tar xzf "$archive" -C "$RUNNER_TEMP"
echo "$RUNNER_TEMP/binaryen-version_133/bin" >> "$GITHUB_PATH"
