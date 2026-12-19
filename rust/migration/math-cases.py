"""Read the reference chapter records produced by parse-host.mjs."""
import collections
import json
import sys

counts = collections.Counter()
for row in sys.stdin:
    for block in json.loads(row)["blocks"]:
        if block.get("type") == "mathDisplay" and "tex" in block:
            counts[(block["tex"], True)] += 1
        for span in block.get("spans", []):
            formula = span.get("math")
            if isinstance(formula, dict) and formula.get("tex"):
                counts[(formula["tex"], False)] += 1
for (tex, display), n in counts.most_common():
    print(json.dumps(dict(tex=tex, display=display, occurrences=n)))
