#!/bin/bash
# Run the end-to-end tests of the 1.x command against the native executable.
#   POSTEXT_BIN=/path/to/postext rust/migration/command-suite.sh [cli design ...]
set -uo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
export POSTEXT_BIN="${POSTEXT_BIN:-$root/packages/postext-rust/target/release/postext-native}"
export BUN="${BUN:-$(command -v bun || echo "$HOME/.bun/bin/bun")}"
export LOGS="${LOGS:-$(mktemp -d)}"
mkdir -p "$LOGS" || exit 1
case "$POSTEXT_BIN" in /*) ;; *) POSTEXT_BIN="$PWD/$POSTEXT_BIN" ;; esac
"$POSTEXT_BIN" --version | grep -q ', native ' || { echo "Expected a native CLI at $POSTEXT_BIN" >&2; exit 1; }
cd "$root/packages/postext-cli" || exit 1
one() {
  local log="$LOGS/$(basename "$1" .test.ts).log" result
  for _ in 1 2 3; do
    "$BUN" test --timeout 60000 "$1" > "$log" 2>&1
    result=$?
    if grep -q '^Ran ' "$log"; then
      [ "$result" = 0 ] && grep -Eq '^ *[1-9][0-9]* pass$' "$log" && grep -Eq '^ *0 fail$' "$log"
      return $?
    fi
    # Bun 1.2 can end before it runs a file. Never retry a failed test.
    [ "$result" = 0 ] || break
  done
  echo "Incomplete test run for $1 ($log)" >&2
  return 1
}
export -f one
if [ "$#" -gt 0 ]; then
  printf 'src/__tests__/%s.test.ts\n' "$@" > "$LOGS/files"
else
  grep -l POSTEXT_BIN src/__tests__/*.test.ts > "$LOGS/files" || exit 1
fi
[ -s "$LOGS/files" ] || exit 1
result=0
xargs -P "${JOBS:-4}" -I{} bash -c 'one "$1"' _ '{}' < "$LOGS/files" || result=1
while IFS= read -r file; do
  cat "$LOGS/$(basename "$file" .test.ts).log"
done < "$LOGS/files" | awk '/^ *[0-9]+ pass$/{p+=$1} /^ *[0-9]+ fail$/{f+=$1} /^\(fail\)/{print} END{print p+0 " passed, " f+0 " failed"; exit !p || f>0}' || result=1
echo "logs in $LOGS"
exit "$result"
