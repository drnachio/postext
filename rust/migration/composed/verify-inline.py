"""Cross-check the pinned 1.x hosts and the standalone native probe."""
from argparse import ArgumentParser
import os
from pathlib import Path
import subprocess
import sys
import tempfile


HERE = Path(__file__).resolve().parent
# Name, common options, native-only options, assertions on the 1.x correction.
CASES = (
    ("code", ["--math-ready"], ["--declared"], []),
    ("placement", ["--math-ready", "--placement"], ["--declared"], []),
    ("direction", ["--directions", "--corrected-labels"], [], []),
    ("neighbours", ["--neighbours"], ["--declared"], []),
    ("object-cells", ["--object-cells"], ["--declared", "--placement"], []),
    ("cell-joins", ["--cell-joins"], ["--declared", "--placement"], []),
    ("cell-runs", ["--cell-runs"], ["--declared"], ["--corrected-code-space"]),
    ("script-joins", ["--cell-joins", "--script-joins"], ["--declared", "--placement"], []),
    ("script-runs", ["--cell-runs", "--script-joins"], ["--declared"], []),
    ("forced", ["--forced"], ["--segments", "--declared"], []),
    ("numbers", ["--numbers"], ["--declared"], []),
    ("joints", ["--joints"], ["--segments"], ["--corrected-spaces", "--corrected-hanging", "--fixed-cells"]),
    ("slashes", ["--joints", "--slashes"], ["--segments", "--edit-joints"], []),
    ("dictionary", ["--joints", "--slashes", "--dictionary"], ["--segments", "--edit-joints"], []),
    ("ragged-dictionary", ["--joints", "--slashes", "--ragged-dictionary"], ["--segments", "--edit-joints"], []),
    ("zones", ["--joints", "--zones"], ["--segments", "--edit-joints"], []),
    ("break-info", ["--break-info"], ["--edit-joints"], []),
    ("thresholds", ["--joints", "--thresholds"], ["--segments", "--edit-joints"], []),
    ("hanging", ["--hanging"], [], ["--corrected-hanging"]),
    ("trimmed", ["--trimmed"], [], []),
    ("suffix", ["--trimmed", "--suffix"], [], ["--corrected-suffix"]),
    ("terminal", ["--terminal"], ["--trimmed"], ["--corrected-terminal"]),
    ("edges", ["--hanging", "--edges"], [], ["--corrected-edges", "--corrected-terminal"]),
    ("divisions", ["--hanging", "--divisions"], [], ["--corrected-cuts"]),
)


def compare(probe, out):
    for name, shared, native, assertions in CASES:
        directory = out / name
        directory.mkdir()
        print(name, *shared, *native, *assertions, flush=True)
        for engine in ("wasm", "native"):
            env = dict(os.environ, POSTEXT_ENGINE=engine, POSTEXT_THREADS="1")
            with (directory / engine).open("xb") as target:
                subprocess.run(["node", HERE / "inline-code.mjs", *shared], check=True,
                               stdout=target, env=env)
        with (directory / "wasm").open("rb") as source, (directory / "rust").open("xb") as target:
            subprocess.run([probe, *shared, *native], stdin=source, stdout=target,
                           check=True, env=dict(os.environ, PATH=""))
        records = [directory / engine for engine in ("wasm", "native", "rust")]
        subprocess.run([sys.executable, "-B", HERE / "inline-code.py", *records, *shared,
                        *assertions, "--require", "--report", directory / "report.json"], check=True)


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("probe", type=Path, help="path to the compiled inline_code Rust example")
    parser.add_argument("--out", type=Path, help="keep all observations in a new directory")
    args = parser.parse_args()
    probe = args.probe.resolve(strict=True)
    if args.out:
        args.out.mkdir()
        compare(probe, args.out)
    else:
        with tempfile.TemporaryDirectory() as work:
            compare(probe, Path(work))


if __name__ == "__main__":
    main()
