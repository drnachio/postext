"""Exercise authored keys through each input path, with no network or private files."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
CLI = ROOT / "packages/postext-cli"
FONT = {"value": 19, "unit": "pt"}
BODY = {"bodyText": {"fontSzie": FONT}}
SPACING = {"layout": {"guterWidth": {"value": 7, "unit": "pt"}}}
BOTH = {**BODY, **SPACING}
FRAME = {"pageTemplates": [{"id": "p", "frames": [{"name": "a", "roatte": 5}]}]}
GOOD = {"bodyText": {"fontSize": FONT}, "layout": {"gutterWidth": {"value": 7, "unit": "pt"}}}
SET = ["--set", "bodyText.fontSzie=" + json.dumps(FONT, separators=(",", ":"))]
CASES = [
    ("plain", {}, []),
    ("correct", GOOD, []),
    ("body", BODY, []),
    ("layout", SPACING, []),
    ("both", BOTH, []),
    ("set", {}, SET),
    ("duplicate", BODY, SET),
    ("frame", FRAME, []),
    ("mixed", {**FRAME, **BOTH}, []),
    ("manifest", {"name": "Example", "config": BOTH}, []),
    ("folder", BOTH, []),
    ("folder-override", BOTH, ["--config", "config.json"]),
    ("chapters", BOTH, []),
    ("non-strict", BODY, []),
    ("fail-on", BODY, ["--fail-on", "unknownConfigKey"]),
]


def run(work, env, cmd, name, value, options):
    project = name.startswith("folder")
    manifest = dict(version=2, id="sample", name="Sample", locale="en",
                    chapters=[dict(file="sample.md", title="Sample")],
                    config=value if name == "folder" else {})
    (work / "book/preset.json").write_text(json.dumps(manifest), encoding="utf-8")
    (work / "config.json").write_text(json.dumps(value), encoding="utf-8")
    args = ["check", "book" if project else "sample.md"]
    if name == "chapters":
        args += ["second.md"]
    if not project and value:
        args += ["--config", "config.json"]
    if name not in ("non-strict", "fail-on"):
        args += ["--strict"]
    start = time.perf_counter_ns()
    proc = subprocess.run([*cmd, *args, *options, "--json", "--offline"], capture_output=True, env=env, cwd=work)
    elapsed = (time.perf_counter_ns() - start) / 1e6
    if proc.returncode not in (0, 3):
        raise RuntimeError(f"{name} returned {proc.returncode} {proc.stderr[:300]!r} {proc.stdout[:200]!r}")
    report = json.loads(proc.stdout)
    assert report["ok"] == (proc.returncode == 0)
    return dict(name=name, exit=proc.returncode, pages=report["pages"],
                warnings=[[w["kind"], w["severity"], w["message"]] for w in report["warnings"]],
                ms=elapsed, internal=report.get("timings", {}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path, help="release postext-native binary")
    parser.add_argument("out", type=Path, help="a new output file")
    parser.add_argument("--bun", type=Path, default=CLI / "node_modules/.bin/bun")
    parser.add_argument("--require", action="store_true", help="check the complete native and host contract")
    args = parser.parse_args()
    hosts = {"wasm": [args.bun.resolve(), CLI / "src/main.ts"],
             "native": [args.bun.resolve(), CLI / "src/main.ts"], "rust": [args.program.resolve()]}
    results = {}
    with tempfile.TemporaryDirectory() as root:
        work = Path(root)
        (work / "book").mkdir()
        for file in ("sample.md", "book/sample.md", "second.md"):
            (work / file).write_text("Sample.\n", encoding="utf-8")
        for host, cmd in hosts.items():
            env = dict(NO_COLOR="1", SOURCE_DATE_EPOCH="1700000000", POSTEXT_CACHE_DIR=str(work / host))
            env = dict(PATH="", **env) if host == "rust" else dict(os.environ, POSTEXT_ENGINE=host, **env)
            rows = results[host] = [run(work, env, cmd, *case) for case in CASES]
            print(host, *[str(r["exit"]) + "/" + str(len(r["warnings"])) for r in rows], flush=True)
    with args.out.open("x", encoding="utf-8") as file:
        json.dump(results, file, ensure_ascii=False, indent=2, allow_nan=False)
        file.write("\n")
    for a, b, r in zip(*results.values(), strict=True):
        for key in ("name", "exit", "pages", "warnings"):
            assert a[key] == b[key], (a["name"], key)
            if args.require:
                assert a[key] == r[key], (a["name"], key, a[key], r[key])


if __name__ == "__main__":
    main()
