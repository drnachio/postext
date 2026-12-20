"""Check each native import and expanded ZIP before reporting times."""
import argparse
import json
from pathlib import Path
import platform
import zipfile
from measure import BASELINE, PROGRAM, compare, digest, read, run_job
from replay import authored, authored_project, raw_asset


def project(path):
    with zipfile.ZipFile(path) as archive:
        names = archive.namelist()
        if len(set(names)) != len(names):
            raise ValueError(f"{path} has duplicate member paths")
        manifest = json.loads(archive.read("preset.json"))
        files = {k: raw_asset(archive.read(k)) for k in names if k != "preset.json"}
        return dict(manifest=manifest, files=files, warnings=[])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("documents", type=Path)
    parser.add_argument("delivery", type=Path)
    parser.add_argument("projects", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--program", type=Path, default=PROGRAM.with_name("idml_books"))
    parser.add_argument("--iterations", type=int, default=101)
    args = parser.parse_args()
    args.out.mkdir()
    controls = {host: read(BASELINE / ("books-" + host + ".json"))["fixtures"]
                for host in ("wasm", "native")}
    fixtures = {}
    for key, info, _ in authored(args.documents, args.delivery):
        request = args.out / (key + ".input")
        request.write_text(json.dumps(dict(key=key, **info)))
        path = args.out / (key + ".postext")
        row = run_job(args.program, request, path, args.iterations)
        got = project(path)
        for host, books in controls.items():
            ref = read(authored_project(args, key, host, books[key]))
            problems = list(compare(ref, got, key))
            if problems:
                raise ValueError(str(problems[:5]))
        row["sha256"] = digest(path)
        fixtures[key] = row
    if any(set(fixtures) != set(c) for c in controls.values()):
        raise ValueError("the book inventory has changed")
    print(json.dumps({"programBytes": args.program.stat().st_size, "platform": platform.platform(),
                      "iterations": args.iterations, "fixtures": fixtures}, separators=(",", ":")))


if __name__ == "__main__":
    main()
