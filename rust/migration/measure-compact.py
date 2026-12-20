"""Check both frozen PVDT host profiles before timing a Rust process per fixture."""
import argparse
import hashlib
import json
import os
import platform
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROGRAM = HERE.parent / "target/release/examples/compact_probe"


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def run(binary, src, dest, n, reuse, retained):
    flags = ["--reuse"] if reuse else ["--retained"] if retained else []
    with subprocess.Popen([binary, src, dest, str(n), *flags], env={"PATH": ""}, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as proc:
        if proc.stdout.readline() != b"@resident\n":
            raise RuntimeError(f"open failed for {src}")
        kib = int(subprocess.check_output(["ps", "-o", "rss=", "-p", str(proc.pid)]))
        proc.stdin.write(b"ok\n")
        proc.stdin.flush()
        result = proc.stdout.read()
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise RuntimeError(f"probe failed for {src} ({proc.returncode})")
    row = json.loads(result)
    row["residentAfterIndex"] = kib * 1024
    row["peakKiB"] = int(usage.ru_maxrss / (1024 if sys.platform == "darwin" else 1))
    row["sha256"] = digest(dest)
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="frames written by compact-host.mjs")
    parser.add_argument("output", type=Path, help="new directory for the rebuilt frames and timings")
    parser.add_argument("--program", type=Path, default=PROGRAM)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--reuse", action="store_true", help="reuse buffers across reads and writes")
    mode.add_argument("--retained", action="store_true", help="measure owned frame and binary queries")
    parser.add_argument("--iterations", type=int, default=101)
    args = parser.parse_args()
    if args.iterations < 1:
        parser.error("at least one observation is required")
    program = args.program.resolve()
    out = args.output.resolve()
    out.mkdir()
    controls = [json.loads((HERE / "baseline" / f"compact-{k}.json").read_text())["fixtures"]
                for k in ("native", "wasm")]
    if controls[0].keys() != controls[1].keys():
        raise ValueError("the two controls name different frames")
    fixtures = {}
    for key in controls[0]:
        name = f"{key}.pvdt"
        src = args.source.resolve() / name
        before = digest(src)
        if any(before != m[key]["sha256"] for m in controls):
            raise ValueError(f"{name} differs from a frozen host control")
        r = run(program, src, out / name, args.iterations, args.reuse, args.retained)
        if r.get("retained", False) != args.retained:
            raise ValueError(f"{name} ran with unexpected ownership mode")
        if args.retained:
            for part in ("page", "block"):
                f = (out / name).with_suffix(f".{part}.pvdt")
                r[part] = {"bytes": f.stat().st_size, "sha256": digest(f)}
        if r["reuse"] != args.reuse:
            raise ValueError(f"{name} ran with unexpected storage mode")
        for field in ("pages", "blocks", "sha256", "byteLength", "stringCount", "f64Count", "deltaIntCount"):
            if any(r[field] != m[key][field] for m in controls):
                raise ValueError(f"{name} differs on {field}")
        fixtures[key] = r
        print(name, before[:12], r["blocks"], "blocks and", r["pages"], "pages match", flush=True)
    data = {"platform": platform.platform(), "binaryBytes": program.stat().st_size,
            "iterations": args.iterations, "fixtures": fixtures}
    (out / "compact-rust.json").write_text(json.dumps(data, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main()
