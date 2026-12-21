"""Time the middle paragraph of an independent sequence of initials or aligned prices.

Input is the unmodified 'initials' run or 'aligned' with --prices.
Use the same binary as for --opening-edits and --price-edits. Its independent reference compositions, memory for old
snapshots and page equality checks count towards RSS, outside edit latency.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys


def run(program, path, count, smoke, prices, wrap):
    controls = map(json.loads, path.read_text().splitlines())
    key = "decimal-comma" if prices else "default"
    row = next(r for r in controls if r["key"] == key)
    story = row["markdown"]
    if prices:
        other = story.replace("12,50", "83,60")
        if wrap:
            other = other.replace("Café", "Té")
            row["wrapPrice"] = True
        assert "12" not in other and "50" not in other and story != other
    else:
        other = story.replace("Half past", "Just past").replace("sky", "sun")
        assert "Half past" not in other and "sky" not in other and story != other
    row["markdown"] = "\n\n".join(story if i == count // 2 else other for i in range(count))
    aliases = Path(__file__).with_name("bound-families.json")
    args = [program.resolve(), "--aliases", aliases, "--price-edits" if prices else "--opening-edits"]
    if smoke:
        args.append("--smoke")
    load = os.getloadavg()[0]
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, env={"PATH": ""}) as proc:
        proc.stdin.write((json.dumps(row) + "\n").encode())
        proc.stdin.close()
        result = proc.stdout.read()
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise RuntimeError(f"probe returned {proc.returncode}")
    edits = json.loads(result)["edits"]
    expected = ["12", "50"] if prices else ["H", "sky"]
    assert [r["from"] for r in edits] == (["Café"] if wrap else expected)
    for r in edits:
        assert len(r["work"]) == (2 if smoke else 101)
        for _, pages, reused, damage in r["work"]:
            if pages + reused != count or damage != 1:
                raise ValueError(f"{count} requested, {pages} updated, {reused} retained, {damage} damaged")
    return dict(pages=count, index=count // 2, peakRSS=usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024),
                load=[load, os.getloadavg()[0]], edits=edits)


def report(row):
    for e in row["edits"]:
        for name in ("preview", "edit"):
            ms = sorted(e["times"][name])
            middle = len(ms) // 2
            indices = [50, 95, 99] if len(ms) == 101 else [middle]
            req, size = (sorted(e[k][name])[middle] for k in ("allocations", "bytes"))
            print(row.get("pages", row.get("key")), e["from"], name, "/".join(f"{ms[i]:.4f}" for i in indices),
                  req, size, e["previews"], e["work"][0], row.get("peakRSS", "-"), row.get("load", "-"), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--program", type=Path, default=Path("target/release/examples/composed_layout"))
    parser.add_argument("--input", type=Path, help="initials or aligned wasm/inputs.ndjson")
    parser.add_argument("--prices", action="store_true", help="use decimal-comma in the aligned panel")
    parser.add_argument("--wrap", action="store_true", help="edit a price label that changes the line count")
    parser.add_argument("--smoke", action="store_true", help="two samples per edit after five warmups")
    parser.add_argument("--pages", nargs="+", type=int, default=[100, 500, 1000, 5000])
    opt = parser.parse_args()
    if not opt.input:
        for record in map(json.loads, opt.out.read_text().splitlines()):
            report(record)
        return
    with opt.out.open("x", encoding="utf-8") as file:
        for count in opt.pages:
            measured = run(opt.program, opt.input, count, opt.smoke, opt.prices or opt.wrap, opt.wrap)
            print(json.dumps(measured, separators=(",", ":"), allow_nan=False), file=file, flush=True)
            report(measured)


if __name__ == "__main__":
    main()
