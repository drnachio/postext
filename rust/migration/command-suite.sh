#!/bin/bash
# Run the tests of the 1.x command on the native one.
#   rust/migration/command-suite.sh [test names, such as "cli design"]
# Needs Bun and packages/postext-rust/target/release/postext-native.
root=$(cd "$(dirname "$0")/../.." && pwd)
export POSTEXT_BIN="$root/packages/postext-rust/target/release/postext-native"
export BUN="${BUN:-$(command -v bun || echo "$HOME/.bun/bin/bun")}"
export LOGS="${LOGS:-$(mktemp -d)}"
mkdir -p "$LOGS"
cd "$root/packages/postext-cli" || exit 1
one() {
  # Bun 1.2 can end before it runs a file: ask again.
  for _ in 1 2 3; do
    "$BUN" test --timeout 60000 "$1" > "$LOGS/$(basename "$1" .test.ts).log" 2>&1
    grep -q '^Ran ' "$LOGS/$(basename "$1" .test.ts).log" && break
  done
}
export -f one
if [ $# -gt 0 ]; then printf 'src/__tests__/%s.test.ts\n' "$@"; else grep -rl POSTEXT_BIN src; fi |
  xargs -P 4 -I{} bash -c 'one {}'
cat "$LOGS"/*.log | awk '/^ *[0-9]+ pass$/{p+=$1} /^ *[0-9]+ fail$/{f+=$1} END{print p+0 " passed, " f+0 " failed"}'
grep -h '^(fail)' "$LOGS"/*.log
echo "logs in $LOGS"
