"""Compare logical EPUB records, preserving discrepancies in the report.

Input folders can be outputs of reader-host.mjs and reader_probe, or the
per-format folders of publication.py. No reference is written or replaced.
"""
import argparse
import collections
import itertools
from pathlib import Path
import posixpath
import sys
import xml.etree.ElementTree as ET
import zipfile


def tag(el):
    return el.tag.split("}")[-1]


def clean(s):
    return " ".join(s.split())


def content(el):
    return clean("".join(el.itertext()))


def read(path, fixed):
    name = "fixed.epub" if fixed else "flow.epub"
    file = path / name
    result = collections.defaultdict(list)
    with zipfile.ZipFile(file / name if file.is_dir() else file) as z:
        container = ET.fromstring(z.read("META-INF/container.xml"))
        opath = container.find(".//{*}rootfile").get("full-path")
        opf = ET.fromstring(z.read(opath))
        entries = {}
        for element in opf.find("{*}metadata"):
            if tag(element) in ("title", "identifier", "language", "creator", "publisher", "date", "rights"):
                result["metadata." + tag(element)].append(content(element))
        for el in opf.find("{*}manifest"):
            f = posixpath.join(posixpath.dirname(opath), el.get("href"))
            entries[el.get("id")] = f
            if "nav" in el.get("properties", "").split():
                for nav in ET.fromstring(z.read(f)).findall(".//{*}nav"):
                    role = nav.get("{http://www.idpf.org/2007/ops}type")
                    for link in nav.findall(".//{*}a"):
                        result["nav." + role].append(content(link))
        for index, item in enumerate(opf.find("{*}spine")):
            path = entries[item.get("idref")]
            doc = ET.fromstring(z.read(path))
            body = doc.find("{*}body")
            result["spine"].append((index, doc.get("lang"), doc.get("dir", "ltr")))
            if fixed:
                # The text layer has no reliable source spaces between lines.
                # Preserve all non-space characters, including automatic hyphens.
                result["pageText"].append("".join(content(body).split()))
                result["backlinks"].append(sum(a.get("role") == "doc-backlink" for a in body.iter()))
                continue
            for el in body.iter():
                if el.get("class") == "pt-lbl":
                    # The 1.x writer prints list markers as text. Compare list
                    # type and item text, not the presentation of the marker.
                    el.text = ""
            for el in body.iter():
                t = tag(el)
                if t in ("p", "h1", "h2", "h3", "h4", "h5", "h6", "blockquote", "pre", "ol",
                         "ul", "li", "strong", "em", "caption", "figcaption", "td", "th", "aside"):
                    result["elements"].append((t, "" if t in ("ol","ul") else content(el), el.get("scope")))
                if t == "img":
                    result["alternative"].append(el.get("alt"))
                if t == "a":
                    value = el.get("href", "")
                    result["links"].append((el.get("role"), content(el), value if ":" in value else "internal"))
                if el.get("role") == "doc-pagebreak":
                    result["pageMarkers"].append(el.get("aria-label"))
    return result


def compare(host, native, fixed):
    left = read(host, fixed)
    right = read(native, fixed)
    diffs = matched = 0
    kind = "fixed" if fixed else "flow"
    for field in sorted(set(left) | set(right)):
        for i, (a, b) in enumerate(itertools.zip_longest(left[field], right[field])):
            if a == b:
                matched += 1
            else:
                print(f"{kind} {field}[{i}] host={a!r} rust={b!r}")
                diffs += 1
    print(f"{kind}: {matched} identical, {diffs} differences")
    return diffs


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host", type=Path)
    parser.add_argument("native", type=Path)
    args = parser.parse_args()
    sys.exit(1 if sum(compare(args.host, args.native, f) for f in (False, True)) else 0)
