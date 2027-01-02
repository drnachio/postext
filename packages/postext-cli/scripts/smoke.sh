#!/bin/sh
# Smoke test of a built executable, on the system it was built for (the
# release workflow runs it on Linux, macOS, Windows and Alpine runners):
# help, a PDF, a page image, a bundle round trip and a Word export, with
# nothing but the executable.
#
#   sh scripts/smoke.sh path/to/postext [expected-version]
set -eu
BIN=$1
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
case "$BIN" in
  *.exe) P="$WORK/postext.exe" ;;
  *) P="$WORK/postext" ;;
esac
cp "$BIN" "$P"
chmod +x "$P"
cd "$WORK"
export POSTEXT_CACHE_DIR="$WORK/.cache"

VERSION=$("$P" --version)
echo "$VERSION"
case "$VERSION" in
  *", native "*) ;;
  *) echo "Expected the native postext executable" >&2; exit 1 ;;
esac
if [ -n "${2:-}" ]; then
  case "$VERSION" in
    "postext $2 (engine $2, native "*) ;;
    *) echo "Expected version $2" >&2; exit 1 ;;
  esac
fi
"$P" > help.txt
grep -q "Usage" help.txt

mkdir -p book
printf -- '---\ntitle: Smoke test\n---\n\n# One\n\nSome *text* and a formula $x^2$.\n' > book/01.md
printf '# Two\n\nMore text.\n' > book/02.md

"$P" pdf book -o book.pdf --offline
head -c 5 book.pdf | grep -q '%PDF-'
"$P" image book --page "#1" -o p1.png --dpi 40 --offline
[ -s p1.png ]
"$P" html book -o book.html --offline -q
grep -q '<!doctype html>' book.html
"$P" pack book -o book.postext --offline -q
"$P" unpack book.postext -o unpacked -q
[ -f unpacked/preset.json ]
"$P" docx book.postext -o book.docx --offline -q
[ -s book.docx ]
"$P" check book --offline --json > check.json
grep -q '"ok": true' check.json
grep -q '"engine": "native"' check.json
grep -q '"measure": "harfbuzz"' check.json

# Loose Markdown must diagnose the original keys before defaults are removed
# from the in-memory bundle (#2560). Use only tools available on Alpine too.
printf 'Sample.\n' > sample.md
printf '%s\n' '{"bodyText":{"fontSzie":{"value":19,"unit":"pt"}},"layout":{"guterWidth":{"value":7,"unit":"pt"}}}' > typo.json
code=0
"$P" check sample.md --config typo.json --offline --strict --json > typo-report.json || code=$?
[ "$code" = 3 ]
grep -q '"ok": false' typo-report.json
[ "$(grep -c '"kind": "unknownConfigKey"' typo-report.json)" = 2 ]
grep -F 'bodyText.fontSzie:' typo-report.json | grep -Fq 'did you mean \"fontSize\"?'
grep -F 'layout.guterWidth:' typo-report.json | grep -Fq 'did you mean \"gutterWidth\"?'
printf '%s\n' '{"bodyText":{"fontSize":{"value":19,"unit":"pt"}},"layout":{"gutterWidth":{"value":7,"unit":"pt"}}}' > valid.json
"$P" check sample.md --config valid.json --offline --strict --json > valid-report.json
grep -q '"ok": true' valid-report.json
grep -Fq '"warnings": []' valid-report.json

echo "smoke test passed: $(uname -s 2>/dev/null || echo windows) $VERSION"
