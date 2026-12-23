"""Check native carets and the actual final selection at generated marks."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import sys
from mixed import check, digest, read, timed


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("direct", type=Path, nargs="?")
    parser.add_argument("bare", type=Path, nargs="?")
    for option in ("before", "check", "output"):
        parser.add_argument("--" + option, type=Path)
    parser.add_argument("--require", action="store_true")
    args = parser.parse_args()
    hosts = ["wasm", "native"]
    rows, other = (read(args.folder / h / "caret-inputs.jsonl") for h in hosts)
    check(rows == other and len(rows) == 32, "source inputs")
    if args.direct is None:
        for item in rows.values():
            print(json.dumps(dict(item, resources=[], inspectStatementCaret=True), ensure_ascii=False))
        return
    check(args.bare is not None, "both Rust projections required")
    runs = {h: read(args.folder / h / "caret-results.jsonl") for h in hosts}
    runs.update(direct=read(args.direct), bare=read(args.bare))
    check(all(list(s) == list(rows) for s in runs.values()), "different cases")
    controls = {h: {k: v["control"] for k, v in records.items()} for h, records in runs.items()}
    for h in hosts:
        check(all(v["host"] == h for v in runs[h].values()), h)
    for a, b in [("wasm", "native"), ("direct", "bare")]:
        for k in rows:
            check(controls[a][k] == controls[b][k], (k, a, b))
    totals, changes = Counter(), {}
    for key, row in rows.items():
        a = controls["wasm"][key]
        b = controls["direct"][key]
        end = row["end"]
        check(a["offsets"] == [end] * 4, (key, "original hit"))
        fields = {k: a[k] == b[k] for k in ("print", "boundary", "offsets", "caret", "rects")}
        fields["targets"] = b["targets"] == a["offsets"]
        totals["hits"] += sum(u == end for u in b["offsets"])
        totals["textTargets"] += sum(u == end for u in b["targets"])
        for name, same in fields.items():
            totals[name] += int(same)
        failed = [name for name, same in fields.items() if not same]
        totals["cases"] += 1
        totals["complete"] += int(not failed)
        if failed:
            changes[key] = failed
        if args.require:
            check(fields["offsets"] and fields["targets"], (key, "source"))
            if not row["wrap"] or fields["print"]:
                check(not failed, (key, failed))
    result = dict(inputs=digest(rows), reference=digest(controls["wasm"]), direct=digest(controls["direct"]),
                  totals=dict(totals), different=changes)
    print(result["totals"], file=sys.stderr)
    if args.before:
        old = json.loads(args.before.read_text())
        for field in ("inputs", "reference"):
            check(result[field] == old[field], field)
    if args.check:
        old = json.loads(args.check.read_text())
        for field, value in result.items():
            check(value == old[field], field)
    if args.output:
        result["medians"] = {h: timed(runs[h]) for h in [*hosts, "direct"]}
        with args.output.open("x") as out:
            print(json.dumps(result, indent=2, allow_nan=False), file=out)


if __name__ == "__main__":
    main()
