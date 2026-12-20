"""Replay a captured set of folio, identity and furniture observations."""
from argparse import ArgumentParser
from collections import Counter
import hashlib
import json
from pathlib import Path
from verify import BASE

FIELDS = ["value", "format", "label", "id", "literal", "footer"]
META = ["restarts", "configWarnings", "warnings"]


def read(path):
    rows = list(map(json.loads, path.open()))
    keyed = {r["key"]: r for r in rows}
    assert rows and len(rows) == len(keyed)
    return keyed


def stable(rows):
    return {k: {name: v for name, v in r.items() if name != "times"} for k, r in rows.items()}


def digest(row):
    return hashlib.sha256(json.dumps(row, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest()


def changes(left, right):
    assert list(left) == list(right)
    for k, ref in left.items():
        obs = right[k]
        for field in META:
            if ref[field] != obs[field]:
                yield [k, field, None, ref[field], obs[field]]
        if len(ref["pages"]) != len(obs["pages"]):
            yield [k, "count", None, len(ref["pages"]), len(obs["pages"])]
        for i, (a, b) in enumerate(zip(ref["pages"], obs["pages"])):
            assert len(a) == len(b) == len(FIELDS)
            for name, x, y in zip(FIELDS, a, b):
                if x != y or type(x) is not type(y):
                    yield [k, name, i, x, y]


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("rust", type=Path)
    parser.add_argument("--wasm", type=Path, default=BASE / "folios-wasm.ndjson")
    parser.add_argument("--native", type=Path, default=BASE / "folios-native.ndjson")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    wasm, addon, rust = map(read, (args.wasm, args.native, args.rust))
    assert list(wasm) == list(addon) and stable(wasm) == stable(addon)
    ref = stable(wasm)
    key = next(iter(ref))
    if key.startswith("book-"):
        assert len(ref) == 1 and len(ref[key]["pages"]) == int(key[5:])
    else:
        assert len(ref) == 187 and sum(len(r["pages"]) for r in ref.values()) == 297
        key = "short"
    assert digest(ref) == json.loads((BASE / "folios.json").read_text())[key]["sha256"], "1.x control changed"
    diffs = list(changes(wasm, rust))
    bad = {d[0] for d in diffs}
    counts = dict(Counter(d[1] for d in diffs))
    print(len(wasm)-len(bad), "/", len(wasm), "documents,", sum(len(v["pages"]) for v in wasm.values()), "pages")
    print(len(diffs), "differences", counts)
    if args.report:
        with args.report.open("x") as f:
            json.dump(dict(differences=diffs, counts=counts), f, ensure_ascii=False)
    return int(bool(diffs))


if __name__ == "__main__":
    raise SystemExit(main())
