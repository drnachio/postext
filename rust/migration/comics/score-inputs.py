"""Add winning pose coordinates for isolated score probes only."""
import json
from pathlib import Path
import sys


def main(folder):
    with (folder / "placement-inputs.jsonl").open(encoding="utf-8") as inputs, \
         (folder / "placement-results.jsonl").open(encoding="utf-8") as results:
        for request, response in zip(inputs, results, strict=True):
            row = json.loads(request)
            outcome = json.loads(response)
            if row["key"] != outcome["key"]:
                raise ValueError("unpaired placement input", row["key"])
            row["winners"] = outcome["control"]["pick"]["placed"]
            print(json.dumps(row, separators=(",", ":"), allow_nan=False))


if __name__ == "__main__":
    main(Path(sys.argv[1]))
