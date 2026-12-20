"""Extract only the 1.x fields covered by the frame session checks.

Supply the modular and pagemarks directories, or the terminal directory
with --terminal.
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
    parser.add_argument("--terminal", action="store_true", help="use only the terminal directory")
    parser.add_argument("inputs", type=Path, nargs="+")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    suites = ["terminal"] if args.terminal else ["modular", "pagemarks"]
    if len(args.inputs) != len(suites):
        parser.error(f"provide the following directories before output: {', '.join(suites)}")
    records = [row for name, path in zip(suites, args.inputs) for row in pinned(name, path)]
    with args.output.open("x", encoding="utf-8") as file:
        for record in records:
            print(json.dumps(record, separators=(",", ":"), allow_nan=False, ensure_ascii=False), file=file)


if __name__ == "__main__":
    main()
