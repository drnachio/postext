"""Check both revisions and every requested publication against direct Rust."""
import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median

from anchor_checks import read, digest, check


def run(args):
    inputs = read(args.inputs)
    counts, records = Counter(), []
    probes = {"compact-empty-local", "compact-poster-local", "expanded-empty-watch", "expanded-poster-watch", "cw-empty"}
    files = ("svg", "png", "pdf", "html", "html-flow", "epub", "epub-fixed", "docx", "facsimile", "idml", "jats")
    for host, previous, current in [("node", args.old_node, args.node), ("wasm", args.old_wasm, args.wasm)]:
        old, new = (json.loads((f/"run.json").read_text()) for f in (previous, current))
        check(old["legacy"] and not new["legacy"], host)
        check(all(not r["smoke"] and r["node"] == (host == "node") for r in (old, new)), host)
        for key, a, b in zip(inputs, old["rows"], new["rows"], strict=True):
            check(key == a["key"] == b["key"] and len(a["states"]) == len(b["states"]) == 2, key)
            for x, y in zip(a["states"], b["states"], strict=True):
                check(x["page"] == y["page"] and x["fragment"] == y["fragment"], key)
                check(x["video"] is None and y["video"]["jsonBytes"] > 0, key)
                check(x["plain"]["jsonBytes"] == y["plain"]["jsonBytes"], (key, "fragment"))
                counts["states"] += 1
            check(set(b["published"]) == (set(files) if key in probes else set()), key)
            for name, length in b["published"].items():
                direct = (args.direct/key/name/"book").read_bytes()
                check(len(direct) == length and direct == (current/key/name).read_bytes(), (host, key, name))
                counts["files"] += 1
                counts["bytes"] += length
            records.append(dict(host=host, request=digest(inputs[key]), before=a["states"], **b))
        for operation in ("plain", "video"):
            samples = [state[operation] for row in new["rows"] for state in row["states"]]
            print(host, operation, [median(s["ms"][i] for s in samples) for i in range(3)],
                  median(s["jsonBytes"] for s in samples))
    check(counts["states"] == 204 and counts["files"] == 110, counts)
    print(counts)
    if args.output:
        with args.output.open("x") as f:
            print(json.dumps(dict(samples=101, percentiles=[50, 95, 99], counts=counts, rows=records),
                             separators=(",", ":"), allow_nan=False), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "direct", "old_node", "old_wasm", "node", "wasm"):
        p.add_argument(name, type=Path)
    p.add_argument("--output", type=Path)
    run(p.parse_args())
