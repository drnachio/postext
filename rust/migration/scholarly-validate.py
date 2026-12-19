"""Check XML and local sidecars against the NLM DTD set. No network resolution."""
from collections import Counter
import json
from pathlib import Path
import subprocess
import sys

source = Path(sys.argv[1])
root = Path(sys.argv[2])
paths = {}
for path in root.rglob("*.dtd"):
    if "__MACOSX" not in path.parts:
        paths[path.name] = path.resolve()
counts = Counter()
failed = []
for number, line in enumerate(source.open(), 1):
    case = json.loads(line)
    spec = case["options"]
    if case["format"] == "bits":
        version = spec.get("version", "2.2").replace(".", "-")
        dtd = f"BITS-book{version}.dtd"
    else:
        version = spec.get("version", "1.4").replace(".", "-")
        tag = {"publishing": "journalpublishing", "archiving": "archivearticle",
               "authoring": "articleauthoring"}[spec.get("tagSet", "publishing")]
        dtd = f"JATS-{tag}{version}-mathml3.dtd"
    if dtd not in paths:
        raise SystemExit(f"missing local DTD: {dtd}")
    if "xml" not in case:
        failed.append([number, dtd, case.get("error", "no XML")])
        continue
    xml = case["xml"]
    result = subprocess.run(["xmllint", "--noout", "--nonet", "--dtdvalid", paths[dtd], "-"],
                            input=xml, text=True, capture_output=True)
    if result.returncode:
        failed.append([number, dtd, result.stderr.strip()[:850]])
        continue
    for item in case["assets"]:
        if 'xlink:href="' + item["path"] + '"' not in xml or not item["bytes"]:
            raise SystemExit(f"unreferenced or empty asset at input {number}")
    counts[dtd] += 1
print(json.dumps(dict(valid=counts, failed=failed)))
if failed or not counts:
    raise SystemExit(1)
