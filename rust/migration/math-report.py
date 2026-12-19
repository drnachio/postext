"""Check both reference engines and save separate raw timings without the corpus."""
import hashlib
import itertools
import json
import sys
from pathlib import Path

a, b = [Path(s) for s in sys.argv[1:]]
metadata = [json.loads(Path(str(s) + "-log").read_text().splitlines()[-1]) for s in (a, b)]
times = [[], []]
seen, valid, occurrences = 0, 0, 0
digest = hashlib.sha256()
with a.open() as first, b.open() as second:
    for x, y in itertools.zip_longest(first, second):
        if not x or not y:
            raise SystemExit("unequal record count")
        values = [json.loads(x), json.loads(y)]
        for data, samples in zip(values, times):
            samples.append([data.pop("mathMs"), data.pop("brailleMs")])
        if values[0] != values[1]:
            raise SystemExit(f"mismatch at {seen}")
        seen += 1
        item = values[0]
        occurrences += item["occurrences"]
        valid += int(bool(item["braille"]))
        digest.update((json.dumps(item, separators=(",", ":")) + "\n").encode())
if not seen:
    raise SystemExit("missing formula records")
print(json.dumps(dict(unique=seen, returnedBraille=valid, occurrences=occurrences,
                      referenceSHA256=digest.hexdigest(), columns=["mathMs", "brailleMs"],
                      runs=[dict(**info, samples=t) for info, t in zip(metadata, times)]),
                 separators=(",", ":")))
