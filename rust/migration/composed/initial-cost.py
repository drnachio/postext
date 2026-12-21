"""Time the middle paragraph of independent initials, aligned prices or ruby pages.

Use the 'initials' run, the 'aligned' run with --prices or reading-book.json
with --readings. The probe's two independent compositions, old snapshots
and equality checks count towards RSS, outside edit latency.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys


def reading_page(path, vertical):
    config = json.loads(path.read_text())["config"]
    config["layout"]["writingMode"] = "vertical-rl" if vertical else "horizontal-tb"
    size = {"value": 470, "unit": "px"}
    config["pageTemplates"] = [{"id": "p", "frames": [{"name": "a", "width": size, "height": size}]}]
    return dict(config=config, key="ruby", resources=[],
                markdown="::::page{template=p}\n:::frame{slot=a}\n私の{先生|せん|せい}は{本|ほん}を見た。\n:::\n::::")


def run(program, path, count, smoke, prices, wrap, ruby=False, vertical=False, divisions=False):
    if divisions:
        row = json.loads(path.read_text())
    elif ruby:
        row = reading_page(path, vertical)
    else:
        controls = map(json.loads, path.read_text().splitlines())
        key = "decimal-comma" if prices else "default"
        row = next(r for r in controls if r["key"] == key)
    story = row["markdown"]
    if divisions:
        other = "echo now end."
    elif ruby:
        other = story.replace("{先生|せん|せい}", "本")
        assert "先生" not in other and "せん" not in other
    elif prices:
        other = story.replace("12,50", "83,60")
        if wrap:
            other = other.replace("Café", "Té")
            row["wrapPrice"] = True
        assert "12" not in other and "50" not in other and story != other
    else:
        other = story.replace("Half past", "Just past").replace("sky", "sun")
        assert "Half past" not in other and "sky" not in other and story != other
    if divisions:
        if count < 4:
            raise ValueError("the division control requires at least four pages")
        pages = [other] * count
        pages[count // 2] = story
        pages[-1] = "echo **PDF/X** end."
        row["markdown"] = "\n\n:::pagebreak\n\n".join(pages)
    else:
        row["markdown"] = "\n\n".join(story if i == count // 2 else other for i in range(count))
    aliases = Path(__file__).with_name("bound-families.json")
    args = ([program.resolve(), "--division-edits"] if divisions else
            [program.resolve(), "--reading-edits"] if ruby else
            [program.resolve(), "--aliases", aliases, "--price-edits" if prices else "--opening-edits"])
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
    expected = ["先生", "せん"] if ruby else ["12", "50"] if prices else ["H", "sky"]
    if divisions:
        expected = ["PDF/UA", "PDF/UA"]
        assert [r["to"] for r in edits] == ["CLIMATE", "PDF/X"]
    assert [r["from"] for r in edits] == (["Café"] if wrap else expected)
    for r in edits:
        assert len(r["work"]) == (2 if smoke else 101)
        for _, pages, reused, damage in r["work"]:
            if pages + reused != count or damage != 1 or (divisions and pages != 1):
                raise ValueError(f"{count} requested, {pages} updated, {reused} retained, {damage} damaged")
    return dict(pages=count, index=count // 2, peakRSS=usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024),
                **({"writing": row["config"]["layout"]["writingMode"]} if ruby else {}),
                load=[load, os.getloadavg()[0]], edits=edits)


def report(row):
    for e in row["edits"]:
        for name in ("preview", "edit"):
            ms = sorted(e["times"][name])
            middle = len(ms) // 2
            indices = [50, 95, 99] if len(ms) == 101 else [middle]
            req, size = (sorted(e[k][name])[middle] for k in ("allocations", "bytes"))
            print(row.get("pages", row.get("key")), e["from"], e["to"], name, "/".join(f"{ms[i]:.4f}" for i in indices),
                  req, size, e["preserved"], e["local"], e["work"][0], row.get("peakRSS", "-"), row.get("load", "-"), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--program", type=Path, default=Path("target/release/examples/composed_layout"))
    parser.add_argument("--input", type=Path, help="initials or aligned wasm/inputs.ndjson, or reading-book.json")
    parser.add_argument("--prices", action="store_true", help="use decimal-comma in the aligned panel")
    parser.add_argument("--wrap", action="store_true", help="edit a price label that changes the line count")
    parser.add_argument("--divisions", action="store_true", help="use word-cost.json and change an overwide word")
    parser.add_argument("--readings", action="store_true", help="use reading-book.json and change a base and reading")
    parser.add_argument("--vertical", action="store_true", help="set the ruby pages in vertical columns")
    parser.add_argument("--smoke", action="store_true", help="two samples per edit after five warmups")
    parser.add_argument("--pages", nargs="+", type=int, default=[100, 500, 1000, 5000])
    opt = parser.parse_args()
    if opt.divisions and any((opt.readings, opt.prices, opt.wrap, opt.vertical)):
        parser.error("--divisions is a separate flow control")
    if (opt.readings and (opt.prices or opt.wrap)) or (opt.vertical and not opt.readings):
        parser.error("--vertical needs --readings, which excludes --prices and --wrap")
    if not opt.input:
        for record in map(json.loads, opt.out.read_text().splitlines()):
            report(record)
        return
    with opt.out.open("x", encoding="utf-8") as file:
        for count in opt.pages:
            measured = run(opt.program, opt.input, count, opt.smoke, opt.prices or opt.wrap, opt.wrap,
                           opt.readings, opt.vertical, opt.divisions)
            print(json.dumps(measured, separators=(",", ":"), allow_nan=False), file=file, flush=True)
            report(measured)


if __name__ == "__main__":
    main()
