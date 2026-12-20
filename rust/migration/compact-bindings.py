"""Time the shared library, verifying each result against Rust, Node and WASM."""
import argparse
import json
import os
import platform
import resource
import sys
import time
from hashlib import sha256
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "packages/postext-python/src"))
from postext.session import Library


def measure(samples, count, op, call, *args):
    times = samples[op] = []
    for _ in range(count):
        start = time.perf_counter_ns()
        value = call(*args)
        times.append((time.perf_counter_ns() - start) / 1e6)
    return value


def require(condition, what):
    if not condition:
        raise ValueError(f"{what} differs from control")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("library", type=Path)
    parser.add_argument("frames", type=Path)
    parser.add_argument("rust", type=Path, help="compact-rust.json from --retained")
    parser.add_argument("bindings", type=Path, help="directory with session-wasm.json and session-native.json")
    args = parser.parse_args()
    rust = json.loads(args.rust.read_text())
    count = rust["iterations"]
    hosts = [json.loads((args.bindings / f"session-{k}.json").read_text()) for k in ("native", "wasm")]
    controls = [json.loads((HERE / "baseline" / f"compact-{k}.json").read_text()) for k in ("native", "wasm")]
    frames = rust["fixtures"]
    for other in hosts + controls:
        require(other["fixtures"].keys() == frames.keys(), "fixture names")
    for host in hosts:
        require(host["iterations"] == count and not host["baseline"], "iterations")
    path = args.library.resolve()
    os.environ["PATH"] = ""
    start = time.perf_counter_ns()
    lib = Library(path)
    result = {"backend": "python", "protocol": 1, "runtime": platform.python_version(),
              "binaryBytes": path.stat().st_size, "initMs": (time.perf_counter_ns() - start) / 1e6,
              "iterations": count, "fixtures": {}}
    with lib.session() as session:
        require(session.capabilities().get("compactVdt") == 1, "archive capability")
        for name, row in frames.items():
            raw = (args.frames / (name + ".pvdt")).read_bytes()
            digest = sha256(raw).hexdigest()
            require(row.get("retained") and digest == row["sha256"], name)
            for other in hosts + controls:
                require(other["fixtures"][name]["sha256"] == digest, name)
            samples = {}
            stats = result["fixtures"][name] = {
                "sha256": digest, "bytes": len(raw), "samples": samples,
                "pages": row["pages"], "blocks": row["blocks"],
            }
            measure(samples, count, "control", session.capabilities)
            info = measure(samples, count, "open", session.open_compact, raw)
            for key in ("byteLength", "pages", "blocks", "stringCount", "f64Count", "deltaIntCount"):
                require(row[key] == info[key], f"{name} {key}")
            archive = info["archive"]
            for part, read in (("page", session.compact_page), ("block", session.compact_block)):
                index = row[part + "s"] * 3 // 4
                value = measure(samples, count, part, read, index, archive)
                stats[part] = {"sha256": sha256(value).hexdigest(), "bytes": len(value)}
                for control in [rust, *hosts]:
                    require(stats[part] == control["fixtures"][name][part], f"{name} {part}")
            require(measure(samples, count, "info", session.compact_info, archive) == info, name)
            require(measure(samples, count, "document", session.compact_document, archive) == raw, name)
            session.close_compact(archive)
            print(name, digest[:12], "matches all three controls", file=sys.stderr)
    peak = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    result["peakKiB"] = int(peak / 1024 if sys.platform == "darwin" else peak)
    print(json.dumps(result, separators=(",", ":")))


if __name__ == "__main__":
    main()
