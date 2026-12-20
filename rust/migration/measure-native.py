"""Check the frozen host fingerprints and collect native timing and memory.
The child has no external runtime dependencies. The parent only measures it.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
RUST = ROOT / "rust"
PROGRAM = RUST / "target/release/examples/native_bench"
FONT = ROOT / "packages/postext-cli/fonts/EBGaramond-400.ttf"
REFERENCE = RUST / "migration/baseline"


def run(pages, n, math_references=None, allow_publication=False, program=PROGRAM):
    reference = math_references or REFERENCE
    host = json.loads((reference / f"host-{pages}-wasm.json").read_text())
    addon = json.loads((reference / f"host-{pages}-native.json").read_text())
    sha = hashlib.sha256(FONT.read_bytes()).hexdigest()
    if sha != host["fontSHA256"] or sha != addon["fontSHA256"]:
        raise ValueError("the font changed")
    if n % 2 != host["iterations"] % 2:
        raise ValueError("use an odd number of edits to preserve the final state")
    digests = {name: hashlib.sha256() for name in ("fingerprint", "editedHash")}
    current = None
    data = {}
    memory = {}
    command = [program, str(pages), str(n)]
    if math_references:
        if host.get("scenario") != "math" or addon.get("scenario") != "math":
            raise ValueError("use both host.mjs --math captures for this page count")
        command.append("--math")
        if allow_publication:
            command.append("--allow-publication")
    with subprocess.Popen(command, cwd=RUST, env={"PATH": ""},
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        for line in child.stdout:
            if line.startswith(b"@"):
                current = line[1:].strip().decode()
                if current in ("resident", "peak"):
                    rss = subprocess.check_output(["ps", "-o", "rss=", "-p", str(child.pid)])
                    memory["residentAfterLayout" if current == "resident" else "residentAfterEdits"] = int(rss) * 1024
                    child.stdin.write(b"ok\n")
                    child.stdin.flush()
            elif current == "result":
                data = json.loads(line)
            elif current in digests:
                digests[current].update(line)
            else:
                raise ValueError("unexpected child response")
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise RuntimeError(f"benchmark failed ({child.returncode})")
    data.update(memory)
    data.update(runtime=platform.platform(), binaryBytes=program.stat().st_size,
                fontSHA256=sha, peakIncludingVerificationKiB=int(usage.ru_maxrss / (1024 if sys.platform == "darwin" else 1)))
    data.update({key: digest.hexdigest() for key, digest in digests.items()})
    for key in ["fingerprint", "editedHash", "sourceBytes", "pages"]:
        if data.get(key) != host[key] or data.get(key) != addon[key]:
            raise ValueError(f"{pages} pages, {key} mismatch, Rust {data.get(key)}, host {host[key]}")
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--iterations", type=int, default=101)
    parser.add_argument("--pages", type=int, nargs="+", default=[100, 500, 1000, 5000])
    parser.add_argument("--math-references", type=Path, help="directory with both --math host captures")
    parser.add_argument("--allow-publication", action="store_true", help="record the pre-optimization math fallback")
    parser.add_argument("--program", type=Path, default=PROGRAM, help="use a saved native_bench binary")
    args = parser.parse_args()
    if args.allow_publication and not args.math_references:
        parser.error("--allow-publication is only defined for the math baseline")
    args.out.mkdir(parents=True, exist_ok=False)
    for count in args.pages:
        data = run(count, args.iterations, args.math_references, args.allow_publication, args.program.resolve())
        path = args.out / f"engine-{count}-rust.json"
        path.write_text(json.dumps(data, separators=(",", ":")) + "\n")
        print(f"{count} pages, both fingerprints match, {data['work']}", flush=True)


if __name__ == "__main__":
    main()
