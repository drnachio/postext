"""Verify live page placement against the unchanged TypeScript corpus."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import subprocess
from compare import difference
from verify import BASE, digest, verify, traces


def lines(frame):
    if "lines" in frame:
        return frame["lines"]
    return [line for block in frame["content"] for line in block["lines"]]


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--capture", type=Path)
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--bound", type=Path, help="additional host trace with explicit font substitutions")
    group.add_argument("--jumps", action="store_true", help="use named-page controls with explicit fonts")
    parser.add_argument("--measure", action="store_true", help="time the five selected jump cases")
    parser.add_argument("--authored", action="store_true", help="require all 23 authored jump controls")
    parser.add_argument("--placed", action="store_true", help="require the first 25 placements in the pinned input order")
    parser.add_argument("--read", action="store_true", help="read a captured trace as the second argument")
    parser.add_argument("--report", type=Path)
    parser.add_argument("--require", action="append", default=[], help="require a specific case key")
    opt = parser.parse_args()
    if (opt.measure or opt.authored) and not opt.jumps:
        parser.error("--measure and --authored need --jumps")
    if not opt.jumps:
        verify(opt.out, opt.out.name)
    target = opt.out
    command = [opt.binary]
    if opt.bound or opt.jumps:
        target = opt.bound or opt.out
        pinned = "jumps.sha256" if opt.jumps else "bound.sha256"
        for line in (BASE / pinned).read_text().splitlines():
            expected, file = line.split()
            assert digest((target / file).read_bytes()) == expected, file
        command.extend(["--aliases", Path(__file__).with_name("bound-families.json")])
        if opt.measure:
            command.append("--jumps")
    reference = list(map(json.loads, traces(target / "expected.ndjson")))
    if opt.authored:
        assert len(reference) == 25 and [r["key"] for r in reference[-2:]] == ["idml-reference-0", "idml-book-flow-0"]
        opt.require.extend(row["key"] for row in reference[:23])
    if opt.placed:
        assert len(reference) == 61 and reference[24]["key"] == "school-en"
        opt.require.extend(row["key"] for row in reference[:25])
    if opt.read:
        data = opt.binary.read_bytes()
    else:
        data = subprocess.check_output(command, input=(opt.out / "inputs.ndjson").read_bytes(), env={"PATH": ""})
    if opt.capture:
        with opt.capture.open("xb") as file:
            file.write(data)
    failed = []
    counts = Counter()
    seen = set()
    matched = []
    for ref, row in zip(reference, data.split(b"\n")[:-1], strict=True):
        candidate = json.loads(row)
        name = ref["key"]
        assert name == candidate["key"]
        seen.add(name)
        if opt.measure and name in {"short", "later", "split", "double", "idml-book-flow-0"}:
            for field in ("times", "allocations", "bytes"):
                samples = sorted(candidate[field]["compose"])
                assert len(samples) == 101
                print(name, field, *(samples[i] for i in [50, 95, 99]))
        expected = ref["layout"]
        actual = candidate["layout"]
        start = len(failed)

        def compare(check, where, a, b):
            counts[check] += 1
            delta = difference(a, b)
            if delta:
                p, left, right = delta
                failed.append([name, check, where + p, left, right])
                counts["miss." + check] += 1

        pages = actual.get("pages", [])
        compare("open", "", None, actual.get("error"))
        compare("converged", "", True, actual.get("converged"))
        if opt.jumps:
            missing = "continueTargetMissing"
            compare("jump.missing", "", sum(1 for w in expected["warnings"] if w["kind"] == missing),
                    actual.get("diagnostics", []).count(missing))
        compare("length", "", len(expected["pages"]), len(pages))
        for i, page in enumerate(expected["pages"]):
            at = f"/pages/{i}"
            got = pages[i] if i < len(pages) else {}
            for key in ["index", "width", "height", "contentArea", "pageLabel", "template", "fenceIndex"]:
                compare(key, at, page.get(key), got.get(key))
            compare("names", at, [f["name"] for f in page.get("frames", [])],
                    [f["name"] for f in got.get("frames", [])])
            if "template" not in page:
                continue
            for key in ["role", "attrs", "attrSources", "configPath", "sourceStart", "sourceEnd", "paint", "read"]:
                compare("page." + key, at, page.get(key), got.get(key))
            by_name = {f["name"]: f for f in got.get("frames", [])}
            for frame in page["frames"]:
                path = at + "/" + frame["name"]
                raw = by_name.get(frame["name"], {})
                for key in ["id", "rect", "layer", "rotate", "scale", "overflowPx", "configPath", "styleId",
                            "sourceStart", "sourceEnd", "continuedFrom", "continuesTo"]:
                    compare("frame." + key, path, frame.get(key), raw.get(key))
                a = lines(frame)
                b = lines(raw) if raw else []
                for key, project in [("breaks", lambda x: x[0]), ("ranges", lambda x: x[1:3]),
                                     ("ink", lambda x: x[3]), ("baseline", lambda x: x[4]),
                                     ("hyphens", lambda x: x[5])]:
                    compare("line." + key, path, list(map(project, a)), list(map(project, b)) if raw else None)
        counts["cases"] += 1
        if len(failed) == start:
            matched.append(name)
    assert set(opt.require) <= seen
    for name in sorted(counts):
        if not name.startswith("miss."):
            print(name, counts[name] - counts["miss." + name], "/", counts[name])
    print("Fully matched projections", len(matched), "/", len(reference))
    if opt.report:
        with opt.report.open("x") as file:
            json.dump({"counts": counts, "matched": matched, "differences": failed}, file, ensure_ascii=False)
    problems = failed if not opt.require else [x for x in failed if x[0] in opt.require]
    for key, check, path, a, b in problems[:12]:
        print(key[-49:], check, path, str(a)[:55], "/", str(b)[:55])
    if problems:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
