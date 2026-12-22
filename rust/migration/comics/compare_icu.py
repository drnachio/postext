"""Evaluate the optional ICU4X trial on the exact frozen word segments."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import subprocess

from audit import check, digest, read


def compare(folder, binary):
    controls = read(folder / "segments-results.jsonl")
    cases = read(folder / "segments-inputs.jsonl")
    manifest = Path(__file__).parent.parent / "results/comics-dialogue-before.json"
    frozen = json.loads(manifest.read_text())["segments"]["rows"]
    check(controls.keys() == cases.keys() == frozen.keys(), "word corpus changed")
    lines = "".join(json.dumps(case["text"], ensure_ascii=False) + "\n" for case in cases.values())
    result = subprocess.run([binary.resolve()], input=lines, text=True, capture_output=True, check=True)
    records = list(map(json.loads, result.stdout.splitlines()))
    check(len(records) == len(cases), "incomplete trial")
    changed = {}
    counts = Counter()
    for (key, case), words in zip(cases.items(), records):
        original = controls[key]["control"]
        check(frozen[key]["proof"] == {"input": digest(case), "original": digest(original)}, key)
        if words != original:
            counts["ja" if case["japanese"] else "zh"] += 1
            changed[key] = {"reference": original, "candidate": words}
    return dict(records=len(records), different=len(changed), byLocale=counts, differences=changed)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    report = compare(args.folder, args.binary)
    print(report["records"], report["different"], report["byLocale"])
    if args.output:
        with args.output.open("x") as stream:
            print(json.dumps(report, separators=(",", ":")), file=stream)
