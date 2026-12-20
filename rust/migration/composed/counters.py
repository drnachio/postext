"""Check paper labels, source ranges and measured list geometry."""
from argparse import ArgumentParser
from collections import Counter
import json
from math import isclose
from pathlib import Path
from folios import digest, read, stable
from verify import BASE

HASH = "7611ecdd06ba7e736de20a59b25dcef8d0eb81898a08c406302b1fc9faee5922"
COUNTS = dict(pages=181, heading=80, list=121, paragraph=103, note=60,
              caption=22, marker=121, sources=364, geometry=121)


def changes(left, right):
    assert list(left) == list(right)
    for k in left:
        a, b = left[k]["observed"], right[k]["observed"]
        assert a.keys() == b.keys() == COUNTS.keys()
        for field in COUNTS:
            x, y = a[field], b[field]
            if field == "sources":
                # The public block stream collects note bodies at the end.
                # Page traversal visits them on their respective pages.
                x, y = sorted(x), sorted(y)
            if field == "geometry":
                assert all(len(v) == 6 for v in x + y)
                if len(x) == len(y) and all(isclose(s, t, rel_tol=0, abs_tol=1e-8)
                                            for p, q in zip(x, y) for s, t in zip(p, q)):
                    continue
            if x != y:
                yield [k, field, x, y]


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("rust", type=Path)
    parser.add_argument("--wasm", type=Path, default=BASE / "counters-wasm.ndjson")
    parser.add_argument("--native", type=Path, default=BASE / "counters-native.ndjson")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    wasm, addon, rust = map(read, (args.wasm, args.native, args.rust))
    assert list(wasm) == list(addon) and stable(wasm) == stable(addon)
    assert len(wasm) == 84 and digest(stable(wasm)) == HASH, "1.x control changed"
    for field, n in COUNTS.items():
        assert sum(len(v["observed"][field]) for v in wasm.values()) == n
    diffs = list(changes(wasm, rust))
    bad = {d[0] for d in diffs}
    counts = dict(Counter(d[1] for d in diffs))
    missing = sum(v["missing"] for v in rust.values())
    diagnostics = dict(Counter(d for v in rust.values() for d in v["diagnostics"]))
    print(len(wasm)-len(bad), "/", len(wasm), "documents,", COUNTS["pages"], "expected pages")
    print(len(diffs), "differences", counts)
    print(missing, "missing glyphs, native diagnostics", diagnostics)
    if args.report:
        with args.report.open("x") as f:
            json.dump(dict(differences=diffs, counts=counts, missing=missing,
                           diagnostics=diagnostics), f, ensure_ascii=False)
    return int(bool(diffs or missing or diagnostics != {"unknownNumerals": 1}))


if __name__ == "__main__":
    raise SystemExit(main())
