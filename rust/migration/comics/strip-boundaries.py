"""Pin independent strip controls, including two deliberately strict comparisons."""
import argparse
from collections import Counter
import json
from pathlib import Path
from audit import check, compare, digest, fields, read


def suite(folder, group, expected):
    def load(host, name):
        return read(folder / host / ("strip-" + name + ".jsonl"))
    inputs = load("wasm", "inputs")
    check(inputs == load("native", "inputs"), group, "different 1.x inputs")
    baseline = load("wasm", "results")
    peer = load("native", "results")
    direct, bare = [read(folder / name) for name in ("direct.jsonl", "bare.jsonl")]
    check(len(inputs) == expected, group, "coverage")
    check(all(inputs.keys() == table.keys() for table in (baseline, peer, direct, bare)), group, "keys")
    counts = Counter()
    failures = {}
    controls = []
    actual = []
    for key, job in inputs.items():
        a = baseline[key]["control"]
        b = direct[key]["control"]
        check(a == peer[key]["control"], key, "original hosts differ")
        check(b == bare[key]["control"], key, "direct Rust and bare WASM differ")
        counts.update(fields("strip", a, job))
        fields("strip", b, job)
        controls.append([job, a])
        actual.append([key, b])
        diff = dict(mismatches=0, first=[], maxDelta=0)
        compare(a, b, [], diff)
        if diff["mismatches"]:
            failures[key] = diff
        if group == "fallback":
            above = job["config"]["captionStyle"]["position"] == "above"
            path = f"sections.0.lines.{0 if above else 1}.bbox.width"
            check(diff["first"] == [[path, "126.07999999999998", "127.39199999999997"]], key, "caption")
            check(diff["mismatches"] == 1, key, "new fallback difference")
        elif group == "extension":
            check(job["config"]["layout"]["writingMode"] == "vertical-lr", key)
            before = a["pages"][0]["content"]
            after = b["pages"][0]["content"]
            check(before["width"] < before["height"] and after["width"] > after["height"],
                  key, "the native vertical axes were lost or 1.x now supports this mode")
        else:
            check(not diff["mismatches"], key, diff)
    counts["matched"] = len(inputs) - len(failures)
    counts["different"] = sum(d["mismatches"] for d in failures.values())
    counts["requestedVertical"] = counts.pop("vertical", 0)
    print(group, dict(counts))
    return dict(counts=counts, original=digest(controls), rust=digest(actual), changes=failures)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dir", type=Path)
    parser.add_argument("--require", action="store_true", help="require strict 1.x equality including unsupported inputs")
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    record = {k: suite(args.dir / k, k, n) for k, n in [("boundaries", 102), ("fallback", 6), ("extension", 12)]}
    if args.evidence:
        with args.evidence.open("x") as stream:
            json.dump(record, stream, ensure_ascii=False, indent=2)
            stream.write("\n")
    else:
        pinned = Path(__file__).parent.parent / "results/comics-strip-boundaries.json"
        check(record == json.loads(pinned.read_text()), "strip evidence differs from the published controls")
    if args.require:
        check(not any(r["changes"] for r in record.values()), "1.x strip differences remain")


if __name__ == "__main__":
    main()
