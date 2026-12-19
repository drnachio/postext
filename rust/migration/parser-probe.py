"""Run a local parser binary on tracked public Markdown, without a JS host."""
from collections import Counter
import json
from pathlib import Path
import struct
import subprocess
import sys
from zipfile import ZipFile

paths = subprocess.check_output(
    ["git", "ls-files", "apps/web/public/cookbook/**/*.postext", "apps/web/public/bundles/*.postext",
     "apps/web/public/presets/*/chapters/*.md"], text=True).splitlines()
samples = []
for name in paths:
    if name.endswith(".md"):
        samples.append(("presets/" + name.split("/")[4], name, Path(name).read_bytes()))
    else:
        with ZipFile(name) as bundle:
            for file in bundle.namelist():
                if file.endswith(".md") and not file.startswith((".", "__MACOSX/")):
                    samples.append((name.split("/")[3], name + "#" + file, bundle.read(file)))
payload = b"".join(struct.pack("<I", len(data)) + data for _, _, data in samples)
results = subprocess.run([sys.argv[1]], input=payload, stdout=subprocess.PIPE, check=True).stdout.splitlines()
totals = {}
for (group, path, _), result in zip(samples, results, strict=True):
    counts = totals.setdefault(group, Counter())
    counts[result.decode()] += 1
    if "--detail" in sys.argv:
        print(result.decode(), path, file=sys.stderr)
assert results, "no public corpus found"
print(json.dumps(totals, sort_keys=True, indent=2))
