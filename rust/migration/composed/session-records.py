"""Extract only the 1.x fields covered by the frame session checks.

Supply the output directories from the modular and pagemarks paired runs.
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
    parser.add_argument("modular", type=Path)
    parser.add_argument("pagemarks", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    records = [*pinned("modular", args.modular), *pinned("pagemarks", args.pagemarks)]
    with args.output.open("x", encoding="utf-8") as file:
        for record in records:
            print(json.dumps(record, separators=(",", ":"), allow_nan=False, ensure_ascii=False), file=file)


if __name__ == "__main__":
    main()
