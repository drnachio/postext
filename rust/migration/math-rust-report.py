"""Time the native probe and keep a per-input ledger, without accepting differences."""
from collections import Counter
import hashlib
import itertools
import json
from pathlib import Path
import sys

reference, trial = map(Path, sys.argv[1:])
baseline = json.loads((Path(__file__).parent / "baseline/math.json").read_text())
digest = hashlib.sha256()
rows, differences = [], []
counts, uses = Counter(), Counter()
with reference.open() as old, trial.open() as new:
    for number, (x, y) in enumerate(itertools.zip_longest(old, new), 1):
        if not x or not y:
            raise SystemExit("different formula counts")
        a, b = json.loads(x), json.loads(y)
        if any(a[k] != b[k] for k in ("tex", "display", "occurrences")):
            raise SystemExit("different input order")
        n = a["occurrences"]
        del a["mathMs"], a["brailleMs"]
        digest.update((json.dumps(a, separators=(",", ":")) + "\n").encode())
        rows.append([b["mathMs"], b["brailleMs"]])
        checks = {"mathml": all(a["math"][k] == b.get(k) for k in ("mathml", "labels", "unknownMacros", "unsupported"))
                  and "error" not in a["math"],
                  "inspectedNemeth": bool(a["braille"]) and b["braille"] == a["braille"],
                  "directNemeth": b["directNemeth"] and b["braille"] == a["braille"]}
        for k, same in {**checks, "total": True}.items():
            if same:
                counts[k] += 1
                uses[k] += n
        if all(checks.values()):
            continue
        key = ("display\n" if a["display"] else "inline\n") + a["tex"]
        rec = dict(index=number, occurrences=n, sha256=hashlib.sha256(key.encode()).hexdigest(),
                   different=[k for k, same in checks.items() if not same])
        if "error" in a["math"]:
            rec["hostError"] = a["math"]["error"]
        if not b["directNemeth"]:
            rec["fallback"] = b.get("unknownMacros") or b.get("error") or "unsupported Nemeth sign or construction"
        if not checks["inspectedNemeth"] and a["ascii"] and b["ascii"]:
            pos = next(i for i, (l, r) in enumerate(itertools.zip_longest(a["ascii"], b["ascii"])) if l != r)
            rec["firstCell"] = pos
            window = slice(max(0, pos - 5), pos + 9)
            rec["reference"] = a["ascii"][window]
            rec["rust"] = b["ascii"][window]
        differences.append(rec)
if digest.hexdigest() != baseline["referenceSHA256"]:
    raise SystemExit("unrecognised reference capture: keep it separate and audit the inputs")
print(json.dumps(dict(backend="native-rust", referenceSHA256=digest.hexdigest(), columns=baseline["columns"],
                      counts=counts, occurrences=uses, differences=differences, samples=rows),
                 separators=(",", ":")))
