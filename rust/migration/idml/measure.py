"""Check Rust IDML fields against the two frozen 1.x controls without updating them."""
import argparse
import hashlib
import json
import os
import platform
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASELINE = HERE.parent / "baseline/idml"
ROOT = HERE.parents[2]
PROGRAM = ROOT / "rust/target/release/examples/idml_probe"
DESIGN = """domVersion product name cmykProfile rgbProfile languages layers sections hyperlinks destinations
bookmarks topics conditions conditionSets activeConditionSet textVariables crossReferenceFormats numberingLists
storyList parts""".split()
RESOURCES = "preferences swatches strokeStyles fonts styles".split()


def read(path):
    return json.loads(path.read_bytes())


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def run_job(binary, src, dest, n, flags=()):
    with subprocess.Popen([binary, src, dest, str(n), *flags], env={"PATH": ""}, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as proc:
        if proc.stdout.readline() != b"@resident\n":
            raise RuntimeError(f"probe failed on {src}")
        kib = int(subprocess.check_output(["ps", "-o", "rss=", "-p", str(proc.pid)]))
        proc.stdin.write(b"ok\n")
        proc.stdin.flush()
        result = proc.stdout.read()
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise RuntimeError(f"probe failed for {src} ({proc.returncode})")
    row = json.loads(result)
    row["resident"] = kib * 1024
    row["peakKiB"] = int(usage.ru_maxrss / (1024 if sys.platform == "darwin" else 1))
    return row


def run(binary, src, dest, n, flags=()):
    row = run_job(binary, src, dest, n, flags)
    row["sha256"] = digest(src)
    return row


def compare(want, got, path):
    if isinstance(want, dict) and isinstance(got, dict):
        for key in want:
            if key not in got:
                yield f"{path}.{key} missing"
            else:
                yield from compare(want[key], got[key], f"{path}.{key}")
        for key in got.keys() - want.keys():
            yield f"{path}.{key} unexpected"
    elif isinstance(want, list) and isinstance(got, list):
        if len(got) != len(want):
            yield f"{path} expected {len(want)} entries, got {len(got)}"
        for i, (a, b) in enumerate(zip(want, got)):
            yield from compare(a, b, f"{path}[{i}]")
    elif want != got or isinstance(want, bool) != isinstance(got, bool):
        yield f"{path} expected {repr(want)[:95]}, got {repr(got)[:95]}"


def verify(control, name, dest, master_control=None):
    def expected(section):
        return read(control / f"{name}.{section}.json")

    def got(section):
        return read(dest / f"{section}.json")

    parts = []
    for i, part in enumerate(got("parts")):
        path = dest / f"{i}.bin"
        parts.append({"path": part, "length": path.stat().st_size, "sha256": digest(path)})
    yield from compare(expected("parts"), parts, f"{name}.parts")
    model = expected("model")
    design = {k: model[k] for k in DESIGN if k in model}
    design["destinations"] = [p for p in design["destinations"] if "story" not in p[1]]
    yield from compare(design, got("design"), f"{name}.design")
    yield from compare({k: model[k] for k in RESOURCES}, got("resources"), f"{name}.resources")
    yield from compare({k: model[k] for k in ("masterSpreads", "spreads")}, got("spreads"), f"{name}.spreads")
    yield from compare(model["warnings"], got("warnings"), f"{name}.warnings")
    yield from compare(model, got("model"), f"{name}.model")
    yield from compare([s["text"] for s in expected("formats")], got("text"), f"{name}.text")
    if master_control is not None:
        source = master_control / f"{name}.master.json"
        for k in ("native", "wasm"):
            master = read(BASELINE / f"master-{k}.json")["fixtures"][name]
            if digest(source) != master["master"]["sha256"]:
                raise ValueError(f"{name} master control changed")
        yield from compare(read(source), got("master"), f"{name}.master")
    yield from compare(expected("formats"), got("formats"), f"{name}.formats")
    yield from compare(expected("colours"), got("colours"), f"{name}.colours")
    yield from compare(expected("order"), got("order"), f"{name}.order")
    yield from compare(expected("inspect"), got("inspect"), f"{name}.inspect")
    yield from compare(expected("geometry"), got("geometry"), f"{name}.geometry")
    yield from compare(expected("styles"), got("styles"), f"{name}.styles")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("control", type=Path, help="directory written by host.mjs")
    parser.add_argument("output", type=Path, help="new directory for Rust results")
    parser.add_argument("--master-control", type=Path, help="directory written by master.mjs")
    parser.add_argument("--program", type=Path, default=PROGRAM)
    parser.add_argument("--iterations", type=int, default=101)
    args = parser.parse_args()
    if args.iterations < 1:
        parser.error("at least one observation is required")
    program = args.program.resolve()
    out = args.output.resolve()
    out.mkdir()
    controls = [read(BASELINE / f"read-{k}.json")["fixtures"] for k in ("native", "wasm")]
    if controls[0].keys() != controls[1].keys():
        raise ValueError("the two controls name different inputs")
    results = {}
    mismatches = 0
    for name, row in controls[0].items():
        src = ROOT / row["source"]
        for controls_by_name in controls:
            spec = controls_by_name[name]
            if spec["sha256"] != digest(src) or spec["length"] != src.stat().st_size:
                raise ValueError(f"{name} input changed")
            for key, section in spec["sections"].items():
                path = args.control / f"{name}.{key}.json"
                if digest(path) != section["sha256"] or path.stat().st_size != section["bytes"]:
                    raise ValueError(f"host control changed for {name}.{key}")
        dest = out / name
        results[name] = run(program, src, dest, args.iterations)
        count = 0
        for message in verify(args.control, name, dest, args.master_control):
            if count < 6:
                print(message, file=sys.stderr)
            count += 1
        print(name, count, "differences", file=sys.stderr)
        mismatches += count
    if mismatches:
        raise SystemExit(f"{mismatches} mismatches, inspect {out}")
    print(json.dumps({"backend": "rust", "platform": platform.platform(), "iterations": args.iterations,
                      "binaryBytes": program.stat().st_size, "fixtures": results}, separators=(",", ":")))


if __name__ == "__main__":
    main()
