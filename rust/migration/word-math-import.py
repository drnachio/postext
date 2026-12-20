"""Package public standalone OMML results without a Postext source map.

Use one equation per document so a single mismatch points to its input.
Word import has no original TeX to fall back on. Keep these records separate
from the controls with bookmarks used by the revision tests.
"""
import argparse
import json
from pathlib import Path
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

CONTENT_TYPES = """<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Override PartName="/word/document.xml"
    ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"""
RELATIONSHIPS = """<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Target="word/document.xml"
    Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument"/>
</Relationships>"""
DOCUMENT = """<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
  xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <w:body><w:p>{}</w:p></w:body>
</w:document>"""


def controls(inputs, output, prefix):
    output.mkdir()
    with (output / "cases.ndjson").open("x", encoding="utf-8") as out:
        for index, path in enumerate(inputs):
            count = 0
            with path.open(encoding="utf-8") as rows:
                for n, line in enumerate(rows):
                    xml = json.loads(line)["omml"]
                    if xml is None:
                        continue
                    name = f"omml-{prefix}-{index}-{n}"
                    with ZipFile(output / (name + ".docx"), "x") as doc:
                        for part, text in (("[Content_Types].xml", CONTENT_TYPES),
                                           ("_rels/.rels", RELATIONSHIPS),
                                           ("word/document.xml", DOCUMENT.format(xml))):
                            doc.writestr(ZipInfo(part), text.encode("utf-8"), compress_type=ZIP_DEFLATED)
                    print(json.dumps({"id": name}), file=out)
                    count += 1
            print(path.name, count)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("inputs", nargs="+", type=Path)
    parser.add_argument("--prefix", type=int, default=0, help="distinguish groups in word-return.mjs")
    args = parser.parse_args()
    controls(args.inputs, args.output, args.prefix)
