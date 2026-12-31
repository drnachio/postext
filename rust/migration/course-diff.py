"""Verify the frozen two-document SCORM case without executing any package code."""
import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path
from zipfile import ZipFile

from course_checks import SCHEMAS, inventory, validate

HOST, RUST = map(Path, sys.argv[1:])


def read(z, i):
    html = z.read(f"sco-{i}.html").decode()
    data = json.loads(re.search('id="pt-scorm">(.+?)</script>', html).group(1))
    records = []
    for doc in data["docs"]:
        page = ET.fromstring(z.read(doc["href"]))
        scripts = [s for s in page.findall(".//{*}script") if s.get("class") == "pt-exercises"]
        assert len(scripts) == 1
        slots = sorted(s.get("data-pt-slot") for s in page.iter() if s.get("data-pt-slot"))
        records.append([scripts[0].get("data-storage-key"), json.loads(scripts[0].text), slots])
    for link in data["toc"]:
        name, fragment = link["href"].split("#")
        assert any(n.get("id") == fragment for n in ET.fromstring(z.read(name)).iter())
        # Destination ids belong to each writer. Compare the resolved page.
        link["href"] = name
    return data, records


for ver in SCHEMAS:
    for mode in ("fixed", "reflowable"):
        filename = f"{ver}-{mode}.zip"
        with ZipFile(HOST / filename) as ref, ZipFile(RUST / filename) as native:
            assert ref.testzip() is None and native.testzip() is None
            for name in ref.namelist():
                if name.endswith((".xsd", ".js")) or name.startswith("player/"):
                    assert ref.read(name) == native.read(name), name
            assert inventory(ref) == inventory(native), filename
            validate(native, ver)
            for i in [1, 2]:
                a, original = read(ref, i)
                b, current = read(native, i)
                if mode == "fixed" and i == 2:
                    # buildDocument was called twice for the original sample.
                    # The Rust snapshot is a single book with a blank verso.
                    assert a["docs"][0]["label"] == "1" and b["docs"][0]["label"] == "3"
                    print(filename, "SCO 2 page label 1 (standalone) / 3 (book)")
                    del a["docs"][0]["label"], b["docs"][0]["label"]
                assert a == b, (filename, i, {k: (a.get(k), b.get(k)) for k in a.keys() | b.keys() if a.get(k) != b.get(k)})
                assert original == current, (filename, i, original, current)
            print(filename, "manifest, dependencies, schemas, player, scoring and responses checked")
