"""Run the same three in-memory jobs as braille-host.mjs from rust/."""
import json
import os
from pathlib import Path
import resource
import subprocess
import sys

source = Path(sys.argv[1])
binary = Path(sys.argv[2]).resolve()
passages = {}
lantern = None
for line in source.open():
    record = json.loads(line)
    if record["test"] != "book":
        continue
    key, opts = record["key"], record["options"]
    if key == "book":
        lantern = {"path": opts["path"]}
    elif key not in {"two chapters", "nemeth", "display", "latex"}:
        passages.setdefault(key, opts["chapters"][0]["markdown"])
    pef = record["pef"]
if len(passages) != 12 or lantern is None:
    raise SystemExit("incomplete reference set")


def chapter(markdown, grade=None):
    return dict(chapters=[dict(id="one.md", markdown=markdown)], lang="en",
                braille={"grade": grade} if grade else {})


jobs = {"lantern": lantern, "passages": chapter("\n\n".join(passages.values()), 2),
        "formula": chapter("An equation $x^2+1$.")}
payload = "".join(json.dumps(dict(key=k, options=v, pef=pef, iterations=101)) + "\n" for k, v in jobs.items())
result = subprocess.run([binary], check=True, input=payload, text=True, stdout=subprocess.PIPE,
                        env={"PATH": ""})
samples = {v["key"]: v["samples"] for v in map(json.loads, result.stdout.splitlines())}
reference = json.loads((Path(__file__).parent / "baseline/braille-wasm.json").read_text())
if samples.keys() != reference["samples"].keys():
    raise SystemExit("missing workload")
for key, rows in samples.items():
    expected = reference["samples"][key]
    if len(rows) != len(expected) or any(row[2:] != old[2:] for row, old in zip(rows, expected)):
        raise SystemExit(f"output changed in {key}")
peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
print(json.dumps(dict(backend="native-rust", columns=reference["columns"], samples=samples,
                      executableBytes=os.stat(binary).st_size,
                      peakKiB=peak // 1024 if sys.platform == "darwin" else peak),
                 separators=(",", ":")))
