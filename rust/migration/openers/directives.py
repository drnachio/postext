"""Verify the actual reading packages and the original authored boundaries.

Read four independent output directories from directives.mjs. Never use a
physical page number to infer a forced break. Keep glyph flow, accessibility
page markers, source order, heading levels and labels as separate checks.
"""
from argparse import ArgumentParser
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
from statistics import median
from xml.etree import ElementTree as ET
from zipfile import ZipFile


def sha(data):
    return hashlib.sha256(data).hexdigest()


def digest(value):
    return sha(json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode())


def local(el):
    return el.tag.split("}")[-1]


def clean(el, labels=True):
    # The first writer emits a list label. The second uses native list
    # semantics. Do not lose or add a source word next to the marker.
    if not labels and "pt-lbl" in el.get("class", "").split():
        return ""
    if local(el) == "br":
        return "\u2028"
    return (el.text or "") + "".join(clean(e, labels) + (e.tail or "") for e in el)


def words(el, labels=True):
    return " ".join(clean(el, labels).split())


CLASS = re.compile(r"pt-space-[1-3]|pt-break-before|page-break")


def rules(css):
    out = []
    for sel, attrs in re.findall(r"([^{}]+)\{([^{}]*)\}", css):
        hit = re.search(r"\.(" + CLASS.pattern + r")\s*$", sel)
        if hit:
            decl = [s.strip().split(":", 1) for s in attrs.split(";") if s.strip()]
            properties = {k.strip(): v.strip() for k, v in decl}
            out.append([hit[1], properties])
    return out


def projection(files, html=False):
    if html:
        source = (files / "flow.html").read_text()
        section = ET.fromstring(source[source.index("<main>"):source.index("</main>") + 7])
        css = "\n".join(re.findall(r"<style[^>]*>(.*?)</style>", source, re.S))
    else:
        with ZipFile(files / "flow.epub") as z:
            assert z.testzip() is None
            section = ET.fromstring(z.read("OEBPS/text/chapter-001.xhtml")).find(".//{*}body")
            css = "\n".join(z.read(n).decode() for n in z.namelist() if n.endswith(".css"))
    assert section is not None
    elements = list(section.iter())
    marks, body, labels, ranks, pages, links, owners = [], [], [], [], [], [], []
    for e in elements:
        name = local(e)
        if name == "a":
            links.append([e.get("href"), words(e)])
        if e.get("role") == "doc-pagebreak":
            pages.append([len(body), e.get("aria-label")])
        if "pt-lbl" in e.get("class", "").split():
            labels.append(words(e))
        heading = re.fullmatch("h[1-6]", name)
        tag = "heading" if heading else name
        active = sorted(c for c in e.get("class", "").split() if CLASS.fullmatch(c))
        if active:
            marks.append([len(body), tag, active])
            owners.append(words(e, False))
        if heading:
            ranks.append([len(body), int(name[1])])
        if heading or name in ("p", "li"):
            body.append([tag, words(e, False), clean(e, False).count("\u2028")])
    styles = rules(css)
    applied = {c for _, _, classes in marks for c in classes}
    assert applied.issubset({name for name, _ in styles}), (files, applied, styles)
    return {
        "marks": marks, "owners": owners, "rules": styles, "body": body, "ranks": ranks,
        "links": links, "hrefs": [link[0] for link in links], "pages": pages, "labels": labels,
    }


def verify(host, data, iterations, count=40):
    seen = set()
    for r in data["results"]:
        assert r["id"] not in seen
        seen.add(r["id"])
        for name in ("flow.epub", "fixed.html", "flow.html"):
            if name not in r:
                assert name == "flow.html" and "directives" in r
                continue
            raw = (host / r["id"] / name).read_bytes()
            info = r[name]
            assert (len(raw), sha(raw)) == (info["bytes"], info["sha256"]), (host, r["id"], name)
            assert len(info["ms"]) == 3 and info["ms"] == sorted(info["ms"])
        assert r["pages"] > 0
    assert len(seen) == count and all(k[:-1] + "1" in seen for k in seen)
    assert data["iterations"] == iterations


def stable(row):
    return {k: {n: v for n, v in info.items() if n != "ms"} if isinstance(info, dict) else info
            for k, info in row.items()}


def cargo(file, n, inputs):
    bench = json.loads(file.read_text())
    assert bench["iterations"] == n
    actual = {(r["id"], r["file"]): r["bytes"] for r in bench["results"]}
    expected = {(key, name): val["bytes"] for key, row in inputs.items()
                for name, val in row.items() if isinstance(val, dict)}
    assert actual == expected and len(actual) == len(bench["results"])
    return bench["results"]


def run(args):
    hosts = ["wasm", "native", "addon", "bare"]
    inputs = {h: json.loads((args.root / h / "run.json").read_text()) for h in hosts}
    iters = 1 if args.smoke else 101
    for host, data in inputs.items():
        verify(args.root / host, data, iters)
        assert data["faces"] == inputs["wasm"]["faces"]
    records = {h: [stable(r) for r in data["results"]] for h, data in inputs.items()}
    for a, b in (("wasm", "native"), ("addon", "bare")):
        for i, j in zip(records[a], records[b], strict=True):
            assert i == j, (a, b, i["id"], i, j)
    counts, differences = Counter(), {}
    cases = {}
    for original, direct in zip(records["wasm"], records["addon"], strict=True):
        name = original["id"]
        assert [name, original["input"]] == [direct["id"], direct["input"]]
        a = projection(args.root / "wasm" / name)
        b = projection(args.root / "addon" / name)
        c = projection(args.root / "addon" / name, True)
        assert b == c, (name, {k: (b[k], c[k]) for k in b if b[k] != c[k]})
        counts.update(states=1, boundaries=len(original["directives"]), blocks=len(a["body"]),
                      referenceMarks=len(a["marks"]), directMarks=len(b["marks"]),
                      forcedByLayout=sum("page-break" in x[2] for x in b["marks"]),
                      directDiagnostics=direct["diagnostics"])
        diff = [k for k in a if a[k] != b[k]]
        counts.update({k: int(k not in diff) for k in a})
        if diff:
            differences[name] = diff
            if args.details:
                print(name, {k: (a[k], b[k]) if k != "body" else next(
                    ((x, y) for x, y in zip(a[k], b[k]) if x != y), "length") for k in diff})
        cases[name] = {
            "input": original["input"], "boundaries": original["directives"],
            "original": {k: a[k] for k in ("marks", "rules", "ranks", "links")},
            "direct": {k: b[k] for k in ("marks", "rules", "ranks", "links")},
            "originalProjection": digest(a), "directProjection": digest(b),
            "originalBytes": digest(original), "directBytes": digest(direct),
        }
    for count in counts:
        counts[count] = int(counts[count])
    report = {
        "reference": {"fonts": inputs["wasm"]["faces"], "original": digest(records["wasm"])},
        "direct": digest(records["addon"]), "counts": dict(counts),
        "differences": differences, "cases": cases,
    }
    print(json.dumps(report["counts"]))
    for label, src in (("before", args.before), ("check", args.check)):
        if not src:
            continue
        old = json.loads(src.read_text())
        if label == "before":
            assert report["reference"] == old["reference"]
            for name, case in cases.items():
                for field in ("input", "boundaries", "original", "originalProjection", "originalBytes"):
                    assert old["cases"][name][field] == case[field], (name, field)
        else:
            for field in report:
                assert old[field] == report[field], field
    if args.require:
        for name, diff in differences.items():
            assert not (set(diff) & {"body", "marks", "owners", "rules", "hrefs"}), (name, diff)
    if args.rust:
        rows = cargo(args.rust, iters, {r["id"]: r for r in records["addon"]})
        if not args.smoke:
            report["cargo"] = rows
    if not args.smoke:
        report["iterations"] = iters
        report["timings"] = {}
        for h, data in inputs.items():
            rows = {r["id"]: {n: v for n, v in r.items() if isinstance(v, dict)} for r in data["results"]}
            report["timings"][h] = rows
            for key in next(iter(rows.values())):
                m = [round(median(r[key]["ms"][i] for r in rows.values()), 6) for i in range(3)]
                print(h, key, m)
    if args.output:
        assert not args.smoke
        with args.output.open("x") as f:
            json.dump(report, f, indent=2, ensure_ascii=False)
            f.write("\n")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    for k in ("before", "check", "output", "rust"):
        parser.add_argument("--" + k, type=Path)
    for k in ("require", "smoke", "details"):
        parser.add_argument("--" + k, action="store_true")
    run(parser.parse_args())
