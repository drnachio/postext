"""Read the actual files from resource-sessions.mjs with independent parsers."""
from argparse import ArgumentParser
import json
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile


def check(ok, detail):
    if not ok:
        raise ValueError(detail)


def elements(root, key):
    return [t for t in root.iter() if t.tag.rsplit("}", 1)[-1] == key]


def content(root):
    return "".join(root.itertext())


def reader(root):
    paragraph, = [e for e in elements(root, "p") if "Véase" in content(e)]
    link, = elements(paragraph, "a")
    key = link.get("href").split("#")[-1]
    target, = [e for e in root.iter() if e.get("id") == key]
    return [content(link), key, target.tag.rsplit("}", 1)[-1]]


def word(path):
    with ZipFile(path) as archive:
        root = ET.fromstring(archive.read("word/document.xml"))
    row, = [p for p in elements(root, "p") if "Véase" in content(p)]
    ns = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
    bookmarks = [b.get(ns + "name") for b in elements(root, "bookmarkStart")]
    links = [h.get(ns + "anchor") for h in elements(row, "hyperlink")]
    fields = [content(t).strip() for t in elements(row, "instrText")]
    for link in links:
        check(link and bookmarks.count(link) == 1, (path, link, bookmarks))
    return ["".join(content(e) for e in elements(row, "t")), links, fields]


def idml(path):
    with ZipFile(path) as archive:
        root = ET.fromstring(archive.read("designmap.xml"))
        destinations = {e.get("Self"): e for e in elements(root, "HyperlinkPageDestination")}
        pages = [e.get("DestinationPage") for e in destinations.values()]
        ids, stories = [], []
        for name in archive.namelist():
            if name.startswith("Stories/") and name.endswith(".xml"):
                story = ET.fromstring(archive.read(name))
                ids.extend(e.get("Self") for e in elements(story, "HyperlinkTextSource"))
                stories.append("".join(content(e) for e in elements(story, "Content")))
        links = elements(root, "Hyperlink")
        check(sorted(ids) == sorted(e.get("Source") for e in links), (path, ids))
        for entry in links:
            dest, = elements(entry, "Destination")
            target = destinations[content(dest)]
            check(entry.get("DestinationUniqueKey") == target.get("DestinationUniqueKey"),
                  (path, entry.get("Self")))
    return [next(s for s in stories if "Véase" in s), pages, len(ids)]


def scholarly(path):
    root = ET.parse(path).getroot()
    link, = elements(root, "xref")
    rid = link.get("rid")
    check(sum(e.get("id") == rid for e in root.iter()) == 1, (path, rid))
    return [content(link), rid, link.get("ref-type")]


def inspect(folder, key, pdf, described):
    def path(ext):
        return folder / (key + "." + ext)

    entry = {}
    with ZipFile(path("epub")) as archive:
        name, = [x for x in archive.namelist() if x.startswith("OEBPS/text/") and x.endswith(".xhtml")]
        entry["epub"] = reader(ET.fromstring(archive.read(name)))
    entry["html"] = reader(ET.fromstring(path("html-flow").read_text().split("\n", 1)[1]))
    entry["idml"] = idml(path("idml"))
    for ext in ["jats", "bits"]:
        entry[ext] = scholarly(path(ext))
    for ext in ["docx", "docx-semantic"]:
        entry[ext] = word(path(ext))
    entry["brf"], = [s.strip() for s in path("brf").read_text().splitlines() if "V!ASE" in s]
    entry["pef"], = [content(e).strip("⠀") for e in elements(ET.parse(path("pef")).getroot(), "row")
                     if "⠧⠮⠁⠎⠑" in content(e)]
    if pdf:
        import pymupdf
        for ext in (["pdf", "pdf2"] if described else ["pdf"]):
            with pymupdf.open(stream=path(ext).read_bytes(), filetype="pdf") as book:
                links = [[i, t.get("page")] for i, p in enumerate(book) for t in p.get_links()]
                annotations = [[p.get_textbox(t["from"]), round(t["to"].x * 100000),
                                round(t["to"].y * 100000)] for p in book for t in p.get_links()]
                if ext == "pdf":
                    entry.update(pdf=links, annotations=annotations)
                else:
                    check(links == entry["pdf"] and annotations == entry["annotations"], (key, ext))
                if described:
                    version = book.metadata["format"]
                    check(version == ("PDF 1.7" if ext == "pdf" else "PDF 2.0"), version)
                    alt = [book.xref_get_key(i, "Alt")[1] for i in range(1, book.xref_length())
                           if book.xref_get_key(i, "S")[1] == "/Figure"]
                    check(alt == ([] if key == "anchor-folio" else ["Velero azul con una vela triangular."]),
                          (key, version, alt))
                    entry[version] = alt
    entry["diagnostics"] = json.loads(path("diagnostics.json").read_text())
    return entry


def require(record, expected, here, key, host):
    dest = "p" if key == "anchor-folio" else "figure"
    for ext in ["html", "epub"]:
        label, _, kind = record[ext]
        check((label, kind) == (expected, dest), (key, ext, label, kind))
    text, pages, sources = record["idml"]
    check("Véase " + expected + "." in text and pages == ["pg" + str(here)] and sources,
          (key, "idml", record["idml"]))
    for ext in ["docx", "docx-semantic"]:
        line, links, fields = record[ext]
        check(len(links) == 1, (key, ext, record[ext]))
        if key == "anchor-folio":
            check(len(fields) == 1 and fields[0].startswith("PAGEREF " + links[0] + " "), (key, ext, fields))
        else:
            check(not fields and line == "Véase " + expected + ".", (key, ext, line))
    if dest == "figure":
        for ext in ["jats", "bits"]:
            check(record[ext] == [expected, "ship", "fig"], (key, ext, record[ext]))
    if "pdf" in record:
        line, = [l for l in host["lines"] if l[2].startswith("Véase ")]
        origin = host["figures"][0][4:6] if host["figures"] else host["lines"][0][5:7]
        check(record["pdf"] == [[line[0], here]], (key, record["pdf"]))
        annotation, = record["annotations"]
        check(annotation[1:] == origin and annotation[0].split() == expected.split(), (key, annotation, origin))


def main(args):
    with args.host.open() as f:
        controls = {r["key"]: r["controls"][0] for r in map(json.loads, f)}
    records = {}
    for data in sorted((args.input / "wasm").glob("*.diagnostics.json")):
        key = data.name.removesuffix(".diagnostics.json")
        for path in data.parent.glob(key + ".*"):
            check(path.read_bytes() == (args.input / "node" / path.name).read_bytes(), path)
        entry = inspect(data.parent, key, not args.without_pdf, args.described)
        label, = [l[2][6:-1] for l in controls[key]["lines"] if l[2].startswith("Véase ")]
        page = controls[key]["figures"][0][0] if controls[key]["figures"] else 0
        if args.require:
            require(entry, label, page, key, controls[key])
        records[key] = dict(expected=label, page=page, **entry)
    check(len(records) == 9, "missing outputs")
    if args.require:
        for key in ["after-page", "before-page", "prefix-folio", "implicit-page"]:
            for mode in ["brf", "pef"]:
                check(records[key][mode] == records["after-default"][mode], (key, mode))
    with args.output.open("x") as f:
        print(json.dumps(records, ensure_ascii=False, indent=2), file=f)
    print(len(records), "documents in both environments")


if __name__ == "__main__":
    p = ArgumentParser(description=__doc__)
    for name in ("input", "host", "output"):
        p.add_argument(name, type=Path)
    p.add_argument("--without-pdf", action="store_true")
    p.add_argument("--require", action="store_true")
    p.add_argument("--described", action="store_true")
    main(p.parse_args())
