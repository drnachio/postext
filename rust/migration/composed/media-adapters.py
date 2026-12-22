"""Pin typed host findings and compare retained queries and command records."""
import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median

from anchor_checks import check, digest


def read(path):
    return json.loads(path.read_text())


def commands(paths, require, size):
    first, second, current = [read(p) for p in paths]
    check(len(first) == size, "command coverage")
    matches, counts, result = 0, [Counter(), Counter()], []
    for a, b, c in zip(first, second, current, strict=True):
        check({k: v for k, v in a.items() if k != "ms"} == {k: v for k, v in b.items() if k != "ms"},
              a["key"])
        for k in ("key", "revision", "pages"):
            check(a[k] == c[k], (a["key"], k))
        for tally, entry in zip(counts, (a, c)):
            tally.update(w["kind"] for w in entry["warnings"])
        matches += a["warnings"] == c["warnings"]
        if require:
            check(a["warnings"] == c["warnings"], (a["key"], a["revision"], a["warnings"], c["warnings"]))
        result.append(dict(key=a["key"], revision=a["revision"], pages=a["pages"], host=a["warnings"],
                           rust=c["warnings"], otherHost=a["others"], otherRust=c["others"],
                           ms=[a["ms"], b["ms"], c["ms"]]))
    return dict(exact=matches, records=counts, medianMs=[median(r["ms"] for r in v) for v in (first, second, current)],
                rows=result)


def sessions(paths, require, size):
    both = [read(p) for p in paths]
    check(all(not x["smoke"] and x["legacy"] != require for x in both), "mode")
    rows = []
    for a, b in zip(*(x["rows"] for x in both), strict=True):
        check(a["key"] == b["key"] and len(a["states"]) == 2, "session identity")
        for rev, (x, y) in enumerate(zip(a["states"], b["states"], strict=True)):
            check({k: v for k, v in x.items() if k != "ms"} == {k: v for k, v in y.items() if k != "ms"},
                  (a["key"], rev, "WASM/Node"))
            if require:
                check(x["reported"] == x["expected"], a["key"])
            rows.append(dict(key=a["key"], revision=rev, **{k: v for k, v in x.items() if k != "ms"},
                             wasm=x["ms"], node=y["ms"]))
    check(len(rows) == 2 * size and len({r["key"] for r in rows}) == size, "session coverage")
    return dict(expected=sum(r["expected"] for r in rows), reported=sum(r["reported"] for r in rows),
                medianMs={k: [median(r[k][i] for r in rows) for i in range(3)] for k in ("wasm", "node")},
                jsonBytes=sum(r["jsonBytes"] for r in rows), rows=rows)


def main(a):
    s = sessions(a.sessions, a.require, 98 if a.literal else 424)
    c = commands(a.commands, a.require, 196 if a.literal else 30)
    print(s["expected"], s["reported"], s["medianMs"], s["jsonBytes"])
    print(c["exact"], c["records"], c["medianMs"])
    result = dict(inputs=digest(list(map(json.loads, a.inputs.read_text(encoding="utf-8").rstrip("\n").split("\n")))), samples=101,
                  percentiles=[50, 95, 99], sessions=s, commands=c)
    if a.before:
        old = read(a.before)
        check(old["inputs"] == result["inputs"], "changed corpus")
        for path, fields in (("commands", ("key", "revision", "pages", "host", "otherHost", "otherRust")),
                             ("sessions", ("key", "revision", "expected"))):
            for x, y in zip(old[path]["rows"], result[path]["rows"], strict=True):
                for k in fields:
                    check(x[k] == y[k], (path, x["key"], x["revision"], k))
                if path == "sessions":
                    check([v["code"] for v in x["prior"]] == [v["code"] for v in y["prior"]], x["key"])
    with a.output.open("x") as f:
        print(json.dumps(result, ensure_ascii=False, separators=(",", ":"), allow_nan=False), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("inputs", type=Path)
    p.add_argument("--sessions", nargs=2, metavar=("WASM", "NODE"), type=Path, required=True)
    p.add_argument("--commands", nargs=3, metavar=("WASM", "NODE", "RUST"), type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--before", type=Path)
    p.add_argument("--require", action="store_true")
    p.add_argument("--literal", action="store_true")
    main(p.parse_args())
