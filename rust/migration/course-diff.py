"""Verify the frozen two-document SCORM case without executing any package code."""
import json
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

HOST, RUST = map(Path, sys.argv[1:])
XML = "{http://www.w3.org/2001/XMLSchema-instance}schemaLocation"
SCHEMAS = {
    "1.2": ["imscp_rootv1p1p2.xsd", "adlcp_rootv1p2.xsd"],
    "2004": ["imscp_v1p1.xsd", "adlcp_v1p3.xsd", "adlseq_v1p3.xsd", "adlnav_v1p3.xsd", "imsss_v1p0.xsd"],
}


def validate(z, version):
    """Use only the schemas actually shipped and inspected below."""
    with TemporaryDirectory() as work:
        root = Path(work)
        for name in z.namelist():
            if name.endswith(".xsd") or name == "imsmanifest.xml":
                assert Path(name).name == name
                (root / name).write_bytes(z.read(name))
        driver = ['<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">']
        for name in SCHEMAS[version]:
            ns = ET.parse(root / name).getroot().get("targetNamespace")
            driver.append(f'<xs:import namespace="{ns}" schemaLocation="{name}"/>')
        driver.append("</xs:schema>")
        (root / "driver.xsd").write_text("".join(driver))
        subprocess.run(["xmllint", "--nonet", "--noout", "--schema", "driver.xsd", "imsmanifest.xml"],
                       cwd=root, check=True)


def inventory(z):
    m = ET.fromstring(z.read("imsmanifest.xml"))
    file_list = [f.get("href") for f in m.findall(".//{*}file")]
    assert len(file_list) == len(set(file_list))
    assert set(file_list) == {n for n in z.namelist() if not n.endswith(".xsd") and n != "imsmanifest.xml"}
    assert all(n in z.namelist() for n in m.get(XML).split()[1::2])
    return [[t.tag, (t.text or "").strip(), t.get("objectiveMeasureWeight"), t.get("satisfiedByMeasure")]
            for t in m.find("{*}organizations").iter()]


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
