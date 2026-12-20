"""Extract only the 1.x fields covered by the frame session checks.

Supply the modular and pagemarks directories, or the terminal directory
with --terminal. Use --boxes with the refit and inherit directories,
--contents with the contents directory, or --panels with ribbons and ribbonfit.
The extractor requires the two unchanged host traces. It refuses to write
to an existing file.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
from verify import BASE, digest, traces


def pinned(name, directory):
    for line in (BASE / (name + ".sha256")).read_text().splitlines():
        expected, file = line.split()
        for host in ("wasm", "native"):
            if digest((directory / host / file).read_bytes()) != expected:
                raise ValueError(f"{name} {host} {file} differs from the original capture")
    for line in traces(directory / "wasm" / "expected.ndjson"):
        row = json.loads(line)
        if name in {"ribbons", "ribbonfit"}:
            pages = row["layout"]["pages"]
            if len(pages) != 1:
                raise ValueError(f"{name} {row['key']} uses more than one sheet")
            yield {"suite": name, "key": row["key"],
                   "frames": [[f["name"], f.get("scale", 1), f["rect"]["x"], f["rect"]["y"],
                               f["furniture"].get("tab"),
                               f["furniture"]["label"], f["furniture"]["title"]]
                              for f in pages[0]["frames"]]}
            continue
        if name == "contents":
            yield {"key": row["key"], "pages": [
                [[r["role"], r["start"], r["end"], r.get("heading"), r.get("page"),
                  r.get("title"), r.get("number"), [m[0] for m in r["marker"]],
                  [s[0] for s in r["leaders"]], [l[:3] for l in r["lines"]]]
                 for r in page["contents"]]
                for page in row["layout"]["pages"]
            ]}
            continue
        if name in {"refit", "inherit"}:
            pages = row["layout"]["pages"]
            if len(pages) != 1:
                raise ValueError(f"{name} {row['key']} uses more than one sheet")
            yield {"suite": name, "key": row["key"],
                   "frames": [[f["name"], f.get("sourceStart"), f.get("sourceEnd"),
                               *[f["rect"][k] for k in ("x", "y", "width", "height")],
                               f.get("scale", 1), f.get("overflowPx", 0)] for f in pages[0]["frames"]]}
            continue
        if name == "terminal":
            layout = row["layout"]
            codes = {"frameOverflow": "frame-overflow", "frameContinuationLimit": "frameContinuationLimit"}
            yield {"key": row["key"], "count": len(layout["pages"]),
                   "last": [[f["name"], f["id"], f.get("scale", 1), f.get("overflowPx", 0)]
                            for f in layout["pages"][-1].get("frames", [])],
                   "warnings": [[codes[w["kind"]], w.get("pageIndex"), w.get("sourceStart"), w.get("sourceEnd")]
                                for w in layout["warnings"] if w["kind"] in codes]}
            continue
        yield {"suite": name, "key": row["key"], "pages": [
            project(name, page) for page in row["layout"]["pages"]
        ]}


def project(name, page):
    if name == "modular":
        return page.get("modules", [])
    return [page["pageLabel"], [
        [f["name"], f.get("continuedFrom"), f.get("continuesTo"), f["marks"]]
        for f in page.get("frames", [])
    ]]


def main():
    parser = ArgumentParser(description=__doc__)
    kinds = parser.add_mutually_exclusive_group()
    kinds.add_argument("--terminal", action="store_true", help="use only the terminal directory")
    kinds.add_argument("--panels", action="store_true", help="check the tab and title projections")
    kinds.add_argument("--contents", action="store_true", help="check the generated heading and part rows")
    kinds.add_argument("--boxes", action="store_true", help="check the refit and inherit directories")
    parser.add_argument("inputs", type=Path, nargs="+")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    suites = ["terminal"] if args.terminal else ["modular", "pagemarks"]
    if args.panels:
        suites = ["ribbons", "ribbonfit"]
    if args.contents:
        suites = ["contents"]
    if args.boxes:
        suites = ["refit", "inherit"]
    if len(args.inputs) != len(suites):
        parser.error(f"provide the following directories before output: {', '.join(suites)}")
    records = [row for name, path in zip(suites, args.inputs) for row in pinned(name, path)]
    if args.boxes:
        directory = args.inputs[1]
        for line in (BASE / "inherit-styles.sha256").read_text().splitlines():
            expected, file = line.split()
            for host in ("wasm", "native"):
                if digest((directory / host / file).read_bytes()) != expected:
                    raise ValueError(f"inherit {host} {file} differs from the original capture")
        issues = {s["key"]: s["issues"] for s in map(json.loads, traces(directory / "wasm" / "styles.ndjson"))}
        for row in records:
            if row["suite"] == "inherit":
                row["issues"] = [[w["kind"], w["path"], w["value"], w.get("suggestion")] for w in issues[row["key"]]]
    with args.output.open("x", encoding="utf-8") as file:
        for record in records:
            print(json.dumps(record, separators=(",", ":"), allow_nan=False, ensure_ascii=False), file=file)


if __name__ == "__main__":
    main()
