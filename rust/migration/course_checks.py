"""Shared inventory and XSD checks for the SCORM archives that the tests generate."""
import subprocess
import xml.etree.ElementTree as ET
from pathlib import Path
from tempfile import TemporaryDirectory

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
