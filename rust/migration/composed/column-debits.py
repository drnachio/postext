"""Check both directions of the final-column edit against #2583 and #2584."""
import argparse
import json
from pathlib import Path
import runpy

root = Path(__file__).resolve().parent
summary = runpy.run_path(str(root / "reflow-report.py"))["summary"]


def run(before, after):
    for series, key in (("tail", "tail-back"), ("folio-edits", "folio-back")):
        evidence = root.parent / "results" / "composed" / (series + "-native-after.json")
        pinned = {row["pages"]: row for row in json.loads(evidence.read_text()) if row["key"] == key}
        for pages in (100, 500, 1000, 5000):
            reference = pinned[pages]
            old, new = (
                summary(folder, key, pages, 101, reference, True, False)
                for folder in (before, after)
            )
            if old["work"] != reference["work"] or new["work"] != reference["work"]:
                raise ValueError((key, pages, old["work"], new["work"]))
            print(key, pages, old["ms"]["edit"], new["ms"]["edit"],
                  old["bytes"]["edit"][0], new["bytes"]["edit"][0])
            yield dict(before=old, after=new)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("before", "after", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    rows = list(run(args.before, args.after))
    with args.output.open("x", encoding="utf-8") as file:
        json.dump(rows, file, allow_nan=False, indent=2)
        file.write("\n")
