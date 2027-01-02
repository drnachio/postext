#!/usr/bin/env bash
# The hosted site and its CI gate must use this checkout's Rust engine,
# including between the last 1.x version bump and the first 2.x release.
set -euo pipefail
cd "$(dirname "$0")/../.."

if [[ -z ${POSTEXT_WEB_WASM:-} || ${VERCEL:-} == 1 ]]; then
  tools=$(mktemp -d)
  trap 'rm -rf -- "$tools"' EXIT
  # Vercel can supply rustup with CARGO_HOME=/cargo, the exact prefix
  # session-wasm.mjs writes in place of machine-specific registry paths.
  # Give the audit a distinct real path even with a preinstalled toolchain.
  if [[ ${VERCEL:-} == 1 ]]; then export CARGO_HOME="$tools/cargo"; fi
  if [[ $(uname -sm) == 'Linux x86_64' ]]; then
    # Some hosted builders have Node but no Rust toolchain manager.
    if ! command -v rustup >/dev/null; then
      export CARGO_HOME="$tools/cargo" RUSTUP_HOME="$tools/rustup"
      curl --fail --location --silent --show-error --retry 3 -o "$tools/rustup-init" \
        https://static.rust-lang.org/rustup/archive/1.29.1/x86_64-unknown-linux-gnu/rustup-init
      printf '%s  %s\n' 'dda7234360b7f578ca8b0ddcb80145646fa61a67c1720a5abc7051b35c9fcb71' "$tools/rustup-init" | sha256sum --check
      chmod 700 "$tools/rustup-init"
      "$tools/rustup-init" -y --no-modify-path --default-toolchain none
      export PATH="$CARGO_HOME/bin:$PATH"
    fi
    RUNNER_TEMP="$tools" GITHUB_PATH="$tools/path" bash .github/scripts/web-tools.sh
    if [[ -s "$tools/path" ]]; then export PATH="$(cat "$tools/path"):$PATH"; fi
  fi
  (cd rust && rustup show active-toolchain && rustup target add wasm32-unknown-unknown)
  export POSTEXT_WEB_WASM="$PWD/rust/target/site/postext.wasm"
  mkdir -p "$(dirname "$POSTEXT_WEB_WASM")"
  node rust/scripts/session-wasm.mjs "$POSTEXT_WEB_WASM" --web
fi

# Turbo runs package builds from their own directories. Hand them absolute
# paths and both digests. Never reuse a previous writer with a new engine.
if [[ $POSTEXT_WEB_WASM != /* ]]; then export POSTEXT_WEB_WASM="$PWD/$POSTEXT_WEB_WASM"; fi
site_digest() {
  node -e "console.log(require('node:crypto').createHash('sha256').update(require('node:fs').readFileSync(process.argv[1])).digest('hex'))" "$1"
}
engine=$(site_digest "$POSTEXT_WEB_WASM")
writers=$(site_digest "$POSTEXT_WEB_WASM.writers.wasm")
if [[ ${POSTEXT_WEB_SHA256:-$engine} != "$engine" || ${POSTEXT_WRITERS_SHA256:-$writers} != "$writers" ]]; then
  echo 'The site engine or writers differ from the requested build.' >&2
  exit 1
fi
export POSTEXT_WEB_SHA256="$engine" POSTEXT_WRITERS_SHA256="$writers"
pnpm turbo run build --filter=web
node rust/migration/site-check.mjs
