"""Compare positions in Rust with both 1.x direction and shaping APIs."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import math
from verify import BASE, traces

SKIP = {0x61C, 0x200E, 0x200F, *range(0x202A, 0x202F), *range(0x2066, 0x206A)}


def read(path):
    rows = list(map(json.loads, traces(path)))
    lookup = {row["key"]: row for row in rows}
    assert len(lookup) == len(rows) == 33
    return lookup


def extract(row):
    return {k: v for k, v in row.items() if k != "times"}


def compare(ref, row):
    # All source characters in the controls use one UTF-16 code unit.
    text = ref["text"]
    assert all(ord(c) < 65536 for c in text)
    order = {index: i for i, index in enumerate(ref["order"])}
    assert len(order) == len(text)
    seen, changes = set(), []
    glyphs = []
    for line in row["lines"]:
        assert text[line["start"]:line["end"]] == line["text"]
        visual = []
        for run in line["runs"]:
            at = run["start"]
            assert text[at:at+len(run["text"])] == run["text"]
            assert math.isfinite(run["width"])
            for i, c in enumerate(run["text"], at):
                if ord(c) not in SKIP:
                    if i in seen:
                        changes.append(["repeated", i])
                    seen.add(i)
                    if run["level"] != ref["levels"][i]:
                        changes.append(["level", i, ref["levels"][i], run["level"]])
            for gid, a, b, advance, x, y in run["glyphs"]:
                assert all(math.isfinite(n) for n in (advance, x, y))
                if not gid or not 0 <= a < b <= len(text):
                    changes.append(["cluster", gid, a, b])
                    continue
                if ord(text[a]) in SKIP:
                    changes.append(["control", a, gid, advance])
                    continue
                glyphs.append((run["face"], gid, a, advance))
                visual.append(a)
        expected = sorted(visual, key=order.get)
        if expected != visual:
            changes.append(["visual", expected, visual])
    for i, c in enumerate(text):
        if not c.isspace() and ord(c) not in SKIP and i not in seen:
            changes.append(["missing", i])
    for word in ref["words"]:
        start = word["start"]
        matching = [(face, gid, i, w) for face, gid, i, w in glyphs if start <= i < start+len(word["word"])]
        shapes = [[gid, i] for face, gid, i, _ in matching if face == word["family"]]
        if shapes != word["glyphs"]:
            changes.append(["shape", start, word["glyphs"], shapes])
        width = sum(w for _, _, _, w in matching)
        if not math.isclose(word["width"], width, abs_tol=1e-8):
            changes.append(["advance", start, word["width"], width])
    return changes


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("rust", type=Path)
    parser.add_argument("--wasm", type=Path, default=BASE / "directions-wasm.ndjson")
    parser.add_argument("--native", type=Path, default=BASE / "directions-native.ndjson")
    parser.add_argument("--report", type=Path)
    opt = parser.parse_args()
    wasm, addon, direct = map(read, (opt.wasm, opt.native, opt.rust))
    assert list(wasm) == list(addon) == list(direct)
    assert all(extract(wasm[k]) == extract(addon[k]) for k in wasm)
    bad = {k: diffs for k in wasm if (diffs := compare(wasm[k], direct[k]))}
    print(len(wasm)-len(bad), "/", len(wasm), "direction controls matched")
    print(sum(len(r["words"]) for r in wasm.values()), "words checked")
    print(dict(Counter(check[0] for data in bad.values() for check in data)))
    for k, data in bad.items():
        print(k, dict(Counter(d[0] for d in data)))
    if opt.report:
        with opt.report.open("x") as f:
            json.dump(bad, f, ensure_ascii=False, separators=(",", ":"))
            f.write("\n")
    raise SystemExit(int(bool(bad)))


if __name__ == "__main__":
    main()
