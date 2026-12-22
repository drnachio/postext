"""Inspect the actual reflowable book, including text carried by cells."""
from collections import Counter
import json
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET
import zipfile


def require(ok, *message):
    if not ok:
        raise ValueError(*message)


def read(path):
    if path.suffix == ".epub":
        with zipfile.ZipFile(path) as book:
            files = [ET.fromstring(book.read(n)) for n in book.namelist() if n.endswith(".xhtml")]
            bodies = [b for node in files for b in node.findall("{*}body") if b.find(".//{*}p") is not None]
            css = "\n".join(book.read(n).decode() for n in book.namelist() if n.endswith(".css"))
    else:
        html = path.read_text()
        bodies = [ET.fromstring(html[html.index("<body"):html.index("</body>") + 7])]
        css = html.split("<style>", 1)[1].split("</style>", 1)[0]
    return bodies, css


def declarations(s):
    out = []
    for declaration in s.strip().split(";"):
        if declaration.strip():
            key, value = declaration.split(":", 1)
            out.append((key.strip(), re.sub(r"\s+", "", value).lower()))
    return sorted(out)


def style(css, name):
    return [p for rule in re.findall(r"(?m)^\." + re.escape(name) + r"\s*\{([^}]+)}", css)
            for p in declarations(rule)]


def tokens(element):
    return element.get("class", "").split()


def scan(path, modern):
    bodies, css = read(path)
    all_text = "".join("".join(b.itertext()) for b in bodies)
    require(not set("\u2064\ue1a0").intersection(all_text), path, "placeholder")
    require(':chip[]{style="field" field="second"}' in all_text, path, "literal brackets")
    labels, samples, anchors, fields = [], [], [], []
    for body in bodies:
        for el in body.iter():
            if el.tag.endswith("}a") or el.tag == "a":
                if el.get("href", "").startswith("https://"):
                    anchors.append(el.get("href"))
            if "pt-swatch" in tokens(el):
                require(el.get("role") == "img" and el.get("aria-label") and not list(el.itertext()), path, el.attrib)
                samples.append((el.get("aria-label"), declarations(el.get("style", ""))))
            if "pt-chip" in tokens(el):
                if modern:
                    require(el.get("dir") == "auto", path, el.attrib)
                    if el.get("data-pt-field"):
                        fields.append((el.get("data-pt-field"), el.get("aria-label")))
                text = "".join(el.itertext())
                marks = [(m.tag.split("}")[-1], "".join(m.itertext())) for m in el.iter() if m is not el]
                labels.append((tokens(el), text, marks))
    require(len(samples) == 12 and len(labels) == 24, path, len(samples), len(labels))
    if modern:
        require(fields == [("row.price", "row.price"), ("answer", "answer")], path, fields)
        require(anchors == ["https://example.org/here", "https://example.org/sea"], path, anchors)
    # Earlier kernels drop surrounding links and field metadata.
    return samples, labels, css


def compare(path, control, edit):
    swatches, labels, css = scan(path, True)
    source, words, rules = control
    source, words = list(source), list(words)
    if edit >= 1:
        words[0] = (words[0][0], "107,50", words[0][2])
    if edit >= 2:
        source[2] = ("#a74120", [(k, v.replace("#1188aacc", "#a74120")) for k, v in source[2][1]])
    if edit >= 3:
        words[1] = (["pt-chip", "pt-chip-field"], "ready", [])
    if edit >= 4:
        words[6] = (words[6][0], "الجزائر", words[6][2])
    for name, actual, expected in (("swatch", swatches, source), ("label", labels, words)):
        for i, (a, b) in enumerate(zip(actual, expected, strict=True)):
            require(a == b, path, name, i, a, b)
    for name in ["pt-chip", "pt-swatch", "pt-chip-empty"] + sorted({classes[1] for classes, _, _ in labels}):
        old = style(rules, name)
        new = style(css, name)
        require(old and not Counter(old) - Counter(new), path, name, old, new)


if __name__ == "__main__":
    wasm, addon, native, sessions = map(Path, sys.argv[1:])
    control = scan(wasm / "flow.epub", False)
    require(scan(addon / "flow.epub", False) == control, "1.x engines disagree")
    for ext in ["html", "epub"]:
        compare(native / ("ua1-flow." + ext), control, 0)
        for i, stem in enumerate(["source", "price", "colour", "value", "rtl"]):
            compare(sessions / (stem + "." + ext), control, i)
    print(json.dumps(dict(editions=12, samples=144, labels=288, fields=24, links=24)))
