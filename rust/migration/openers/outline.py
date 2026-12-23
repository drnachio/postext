"""Verify the HTML outline, visual rank and actual EPUB and NCX destinations."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import re
from statistics import median
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from directives import CLASS, cargo, digest, local, stable, verify, words


def styles(css):
    out = {}
    for selector, block in re.findall(r"([^{}]+)\{([^{}]*)\}", css):
        selector = selector.strip()
        if re.fullmatch(r"h[1-6]|\.(pt-hl-[1-6]|hs-[\w-]+)", selector):
            attrs = {}
            for entry in block.split(";"):
                if not entry.strip():
                    continue
                name, value = entry.split(":", 1)
                attrs[name.strip()] = re.sub(r",\s*", ",", value.strip())
            out[selector] = attrs
    return out


def project(sections, css):
    schema = styles(css)
    body, ranks, classes, links, visual, pages, ids = [], [], [], [], [], [], {}
    for chapter, root in enumerate(sections, 1):
        for el in root.iter():
            tag = local(el)
            if tag == "a":
                links.append([el.get("href"), words(el)])
            if el.get("role") == "doc-pagebreak":
                pages.append([chapter, len(body)])
            if tag == "p":
                body.append([chapter, tag, words(el)])
            if not re.fullmatch(r"h[1-6]", tag):
                continue
            key = f"text/chapter-{chapter:03d}.xhtml#" + el.attrib["id"]
            assert key not in ids, key
            ids[key] = [chapter, len(ranks)]
            body.append([chapter, "heading", words(el)])
            ranks.append([chapter, int(tag[1])])
            names = el.get("class", "").split()
            classes.append([c for c in names if re.fullmatch(r"hs-.+|pt-hl-\d", c) or CLASS.fullmatch(c)])
            # Record the typography of the title. Margins here are the
            # authored heading margins before explicit gap classes apply.
            result = dict(schema[tag])
            for selector, attrs in schema.items():
                if selector.startswith(".") and selector[1:] in names:
                    result.update(attrs)
            for name in names:
                if name.startswith(("pt-hl-", "hs-")):
                    assert "." + name in schema, (name, schema)
            visual.append([result.get(n) for n in (
                "font-family", "font-size", "font-style", "font-weight", "line-height",
                "color", "text-align", "margin",
            )])
    return dict(body=body, ranks=ranks, classes=classes, visual=visual, links=links,
                pages=pages, styles=schema, ids=ids)


def toc(node, target, ncx=False):
    for entry in node:
        if local(entry) != ("navPoint" if ncx else "li"):
            continue
        if ncx:
            href = entry.find("{*}content").attrib["src"]
            label = words(entry.find("{*}navLabel"))
            child = entry
        else:
            link = entry.find("{*}a")
            href, label, child = link.attrib["href"], words(link), entry.find("{*}ol")
        children = list(toc(child, target, ncx)) if child is not None else []
        yield [label, target[href], children]


def package(folder):
    with ZipFile(folder / "flow.epub") as z:
        assert z.testzip() is None
        files = sorted(n for n in z.namelist() if re.fullmatch(r"OEBPS/text/chapter-\d+\.xhtml", n))
        sections = [ET.fromstring(z.read(path)).find(".//{*}body") for path in files]
        result = project(sections, "\n".join(z.read(n).decode() for n in z.namelist() if n.endswith(".css")))
        targets = {file[6:]: [chapter, None] for chapter, file in enumerate(files, 1)}
        targets.update(result["ids"])
        nav = ET.fromstring(z.read("OEBPS/nav.xhtml")).find('.//{*}nav[@role="doc-toc"]')
        result["nav"] = list(toc(nav.find("{*}ol"), targets))
        ncx = ET.fromstring(z.read("OEBPS/toc.ncx")).find(".//{*}navMap")
        assert result["nav"] == list(toc(ncx, targets, True)), folder
    return result


def web(folder):
    source = (folder / "flow.html").read_text()
    main = ET.fromstring(source[source.index("<main>"):source.index("</main>") + 7])
    css = "\n".join(re.findall(r"<style[^>]*>(.*?)</style>", source, re.S))
    return project(list(main), css)


def time(data):
    fields = ("ms", "requests", "allocatedBytes")
    summary = {}
    for name in ("flow.epub", "flow.html", "fixed.html"):
        sample = [r for r in data if r["file"] == name]
        if sample:
            value = {k: median(r[k] for r in sample) for k in fields[1:] if k in sample[0]}
            value["ms"] = [round(median(r["ms"][i] for r in sample), 6) for i in range(3)]
            summary[name] = value
    return summary


def run(args):
    hosts = ("wasm", "native", "addon", "bare")
    data = {h: json.loads((args.root / h / "run.json").read_text()) for h in hosts}
    n = 1 if args.smoke else 101
    inputs = {}
    for h in hosts:
        verify(args.root / h, data[h], n, 36)
        assert data[h]["faces"] == data["wasm"]["faces"]
        inputs[h] = {r["id"]: stable(r) for r in data[h]["results"]}
    assert inputs["wasm"] == inputs["native"]
    assert inputs["addon"] == inputs["bare"]
    differences, counts, cases = {}, Counter(), {}
    for key, src in inputs["wasm"].items():
        dst = inputs["addon"][key]
        assert src["input"] == dst["input"]
        a = package(args.root / "wasm" / key)
        b = package(args.root / "addon" / key)
        c = web(args.root / "addon" / key)
        assert c == {k: b[k] for k in c}, (key, [k for k in c if c[k] != b[k]])
        assert len(a["ranks"]) == (10 if key.startswith("book-") else 6)
        counts.update(states=1, headings=len(a["ranks"]), anchors=len(a["links"]), diagnostics=dst["diagnostics"],
                      lowered=sum(any(n.startswith("pt-hl-") for n in row) for row in a["classes"]))
        diff = [k for k in a if k != "ids" and a[k] != b[k]]
        counts.update({k: int(k not in diff) for k in a if k != "ids"})
        for k in ("body", "ranks", "classes", "visual"):
            counts["equal_" + k] += sum(x == y for x, y in zip(a[k], b[k], strict=True))
        if diff:
            differences[key] = diff
            if args.details:
                print(key, diff)
        cases[key] = dict(input=src["input"], original=digest(a), direct=digest(b),
                          ids=digest(b["ids"]), fixed=dst["fixed.html"]["sha256"],
                          originalRanks=a["ranks"], ranks=b["ranks"], originalNav=a["nav"], nav=b["nav"])
    report = dict(reference=digest(inputs["wasm"]), fonts=data["wasm"]["faces"],
                  direct=digest(inputs["addon"]), counts=dict(counts), cases=cases, differences=differences)
    print(report["counts"])
    if args.before:
        old = json.loads(args.before.read_text())
        for field in ("reference", "fonts"):
            assert old[field] == report[field], field
        for key in cases:
            for field in ("input", "original", "ids", "fixed"):
                assert old["cases"][key][field] == cases[key][field], (key, field)
    if args.check:
        old = json.loads(args.check.read_text())
        for k in report:
            assert old[k] == report[k], k
    if args.require:
        assert not differences, differences
    timings = {}
    if args.rust:
        rows = cargo(args.rust, n, inputs["addon"])
        if not args.smoke:
            timings["rust"] = rows
    if not args.smoke:
        for host in hosts:
            timings[host] = [dict(id=row["id"], file=name, ms=val["ms"], bytes=val["bytes"])
                             for row in data[host]["results"] for name, val in row.items() if isinstance(val, dict)]
        report.update(iterations=n, timings=timings)
        for host, rows in timings.items():
            print(host, time(rows))
    if args.output:
        assert not args.smoke and args.rust
        with args.output.open("x") as f:
            json.dump(report, f, ensure_ascii=False, indent=2, allow_nan=False)
            f.write("\n")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    for name in ("before", "check", "output", "rust"):
        parser.add_argument("--" + name, type=Path)
    for name in ("require", "smoke", "details"):
        parser.add_argument("--" + name, action="store_true")
    run(parser.parse_args())
