"""Freeze the blocks that 1.x reads in manuscripts with an odd space.

  node rust/migration/parse-host.mjs < CASES | python3 rust/migration/stray-spaces.py CASES > OUT

Each case is a short manuscript with one white space other than the blank and
the tab beside a line that opens or closes something. A row holds its name, the
manuscript, its blocks (kind, container, level or depth, words and range) and
its warnings. crates/engine/tests/stray_spaces.rs reads the same manuscripts.
"""
import json
import sys


def block(b):
    name = b.get("containerName") or b.get("directiveName") or b.get("resourceId") or b.get("footnoteDef") or ""
    size = b.get("level") or b.get("depth") or 0
    return [b["type"], name, size, b.get("tex") or b.get("text", ""), b["sourceStart"], b["sourceEnd"]]


rows = []
for case, read in zip(open(sys.argv[1]), sys.stdin):
    chapter, read = json.loads(case)["chapters"][0], json.loads(read)
    kinds = [x["kind"] for x in read.get("issues") or []]
    rows.append(json.dumps([chapter["file"], chapter["markdown"], [block(b) for b in read["blocks"]], kinds]))
print('{"cases":[\n' + ",\n".join(rows) + "\n]}")
