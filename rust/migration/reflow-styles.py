#!/usr/bin/env python3
"""Compare the box rules of reflowable books: reflow-styles.py 1x.jsonl native.jsonl

Declarations are compared by class and part of the box. The native sheet
leaves out what a box shares with the text around it, so a declaration of 1.x
that repeats the default of that text is no difference.
"""
import base64, collections, io, json, re, sys, zipfile

SELECTOR = re.compile(r"aside\.pt-callout-(?!drawn)([\w-]+)(.*)")
DEFAULTS = {"font-size": "1em", "font-weight": "400", "font-style": "normal", "text-indent": "0", "margin-block-end": "0",
            "text-align": "start", "border-top": "none", "border-right": "none", "border-bottom": "none",
            "border-left": "none", "text-decoration": "none", "line-height": "1.5", "margin-block-start": "0",
            "padding-inline-start": "0", "box-decoration-break": "slice", "page-break-after": "avoid", "text-decoration-style": "solid",
            **{f"{name}-{i}": "0" for name in ("margin", "border-radius") for i in range(4)}}
INHERITED = ("font-family", "font-weight", "font-style", "letter-spacing", "word-spacing", "font-feature-settings")
SIDES = ("top", "right", "bottom", "left")

TEXT = re.compile(r"body|p|blockquote|blockquote p|strong|em|li|ul|ol|(?:ul|ol)>li>\.pt-lbl:first-child|a\.pt-(?:ref|noteref)|"
                  r"\.ps-[\w-]+(?:\.pt-ps-mid)?(?: strong| em)?")

def text(selector):
    """The parts of the running text have the same name in both sheets."""
    s = re.sub(r"^\.chapter ", "", selector)
    s = re.sub(r"^p\.ps-", ".ps-", s)
    return s if TEXT.fullmatch(s) else apparatus(s)

def apparatus(s):
    """Notes, generated lists and passages inside the text."""
    s = re.sub(r"\b(?:p|aside|dl|mark|ruby|nav)(?=\.pt-)", "", s).replace("pt-footnote", "footnote")
    # The most particular class of 1.x stands alone in the native sheet.
    s = re.sub(r"\.pt-(dots|side)(?=\.pt-)", "", s)
    if s in ("rt", "dfn", "abbr[title]"):
        return s
    return s if re.match(APPARATUS, s) and not re.search(r"last-child|\b(b|i)$|\.footnotes", s) else None

APPARATUS = re.compile(r"\.(footnote|pt-(toc|bib|gls|margin-gloss|index|pageref|mk-|cs-|sc$|dots|proper|book|side|tcy|upright|"
                       r"sideways|warichu|ruby|kunten|okuri|kaeri|tate))")

TAGS = {"rt": "<rt", "dfn": "<dfn", "abbr[title]": "<abbr", "ul": "<ul", "ol": "<ol", "li": "<li>", "blockquote": "<blockquote", "a.pt-ref": '"pt-ref"', "a.pt-noteref": '"pt-noteref"'}
# The reading column of a page of HTML, and what a tag says by itself.
IGNORED = {("body", n) for n in ("max-width", "overflow-wrap", *(f"{p}-{i}" for p in ("margin", "padding") for i in range(4)))}
IGNORED |= {("a.pt-ref", "font-weight"), ("a.pt-ref", "font-style"), ("ul", "list-style-type"), ("ol", "list-style-type"),
            ("blockquote", "margin-inline-end")}

def used(part, body):
    box, name = part
    if box and f"pt-callout-{box}" not in body:
        return False
    if name == ">.pt-callout-title":
        return 'class="pt-callout-title"' in body
    if name.startswith((".ps-", "aside")) or " .ps-" in name:
        return re.search(r"ps-[\w-]+", name)[0] in body
    marks = re.findall(r"\.((?:pt-|footnote)[\w-]*)", name)
    if marks and APPARATUS.match(name):
        return all(re.search(rf'class="[^"]*(?<![\w-]){m}(?![\w-])', body) for m in marks)
    tag = TAGS.get(re.split(r"[ >]", name)[0])
    return tag is None or tag in body

def epub(text):
    z = zipfile.ZipFile(io.BytesIO(base64.b64decode(text)))
    names = z.namelist()
    css = "\n".join(z.read(n).decode() for n in names if n.endswith(".css"))
    body = "\n".join(z.read(n).decode() for n in names if n.endswith(".xhtml") and "nav" not in n)
    return css, body

def value(v):
    v = v.strip().lower().replace('"', "'").removesuffix("!important")
    v = re.sub(r"(?<![\d.])\.(?=\d)", "0.", v)
    v = re.sub(r"rgba\((\d+), (\d+), (\d+), ([\d.]+)\)", lambda m: "#%02x%02x%02x%02x" % (*map(int, m.groups()[:3]), round(255 * float(m[4]))), v)
    v = re.sub(r"\s*,\s*", ",", v)
    return re.sub(r"(?<![\d.#a-z])-?0(em|px|%)", "0", v)

def spread(v):
    v = v.split()
    return v if len(v) == 4 else [v[0], v[1], v[2], v[1]] if len(v) == 3 else (v * 4)[:4]

def rules(css):
    out = collections.defaultdict(dict)
    css = re.sub(r"/\*.*?\*/|@font-face\s*\{[^}]*\}|@charset[^;]*;", "", css, flags=re.S)
    for selectors, block in re.findall(r"([^{}]+)\{([^{}]*)\}", css):
        for selector in selectors.split(","):
            selector = re.sub(r"\s*([>+])\s*", r"\1", selector.strip())
            m = SELECTOR.fullmatch(selector)
            plain = None if m else text(selector)
            if not m and not plain:
                continue
            for d in filter(None, (d.strip() for d in re.split(r";(?![^(]*\))", block))):
                name, v = d.split(":", 1)
                name, v = name.strip(), value(v)
                # Old names of a property, beside the one that counts.
                if name.startswith(("-epub-", "-webkit-")):
                    continue
                name = "font-variant-caps" if name == "font-variant" else name
                target = out[(m[1], m[2].strip().replace(" p.ps-", " .ps-")) if m else ("", plain)]
                if name in ("margin", "padding", "border-radius"):
                    target.update({f"{name}-{i}": x for i, x in enumerate(spread(v))})
                elif name == "border":
                    target.update({f"border-{side}": v for side in SIDES})
                elif name == "text-decoration" and v != "none":
                    line, *more = v.split()
                    target["text-decoration-line"] = line
                    target.update({"text-decoration-style": x for x in more})
                elif name == "margin-block":
                    target.update(zip(("margin-block-start", "margin-block-end"), v.split() * 2))
                elif name in ("padding-left", "padding-right"):
                    target["padding-" + ("3" if name[-1] == "t" and "left" in name else "1")] = v
                else:
                    target[name] = v
    return out

def main():
    rows = [{r["key"]: r for r in map(json.loads, open(f))} for f in sys.argv[1:3]]
    equal, kinds, samples = 0, collections.Counter(), {}
    for key, old in rows[0].items():
        css, first = epub(old["epub"])
        a, b = rules(css), rules(rows[1][key]["css"])
        # 1.x has one class for the title and the words of the tab.
        for (box, part) in list(a):
            if part == ">.pt-callout-title" and 'class="pt-callout-label"' in rows[1][key]["body"]:
                a[box, ">.pt-callout-label"] = a.pop((box, part))
                b.pop((box, part), None)
        # 1.x names the capitals of a whole box in its text.
        body = rows[1][key]["body"] + (first if "app-" in key else first.replace("pt-sc", ""))
        for (box, part) in list(a):
            if box and part == "li>.pt-lbl:first-child":
                a[box, "ul>" + part] = a.pop((box, part))
                b.pop((box, "ol>" + part), None)
        # 1.x gives a box what differs from the paragraph style itself, and
        # the native sheet the whole style.
        plain = {k for k in a if not k[0] and k[1].startswith(".ps-")}
        for box, part in [k for k in a if k[0] and re.match(r"(div\.pt-(verse|stanza)|p)?\.ps-", k[1])]:
            own = a.pop((box, part))
            if part.startswith("div"):
                continue
            name = part.removeprefix("p")
            a[box, name] = {**a.get(("", name), {}), **a.get((box, name), {}), **own}
        for k in plain:
            if ("", k[1]) not in b:
                for box in {box for box, _ in b if box}:
                    a.setdefault((box, k[1]), a[k])
                a.pop(k)
        a, b = ({k: v for k, v in side.items() if used(k, body)} for side in (a, b))
        diffs = []
        for part in sorted(a.keys() | b.keys()):
            x, y = a.get(part, {}), b.get(part, {})
            base = dict(DEFAULTS, **{"font-family": "'eb garamond',serif"})
            if part[1].startswith(">"):
                box = a.get((part[0], ""), {})
                base.update({k: box[k] for k in INHERITED if k in box})
            for name in sorted(x.keys() | y.keys()):
                u, v = x.get(name), y.get(name)
                if u != v and (part[1], name) not in IGNORED and not (v is None and u == base.get(name)) and not (u is None and v == base.get(name)):
                    diffs.append((part[1], name, u, v))
        equal += not diffs
        for part, name, u, v in diffs:
            kinds[part, name] += 1
            samples.setdefault((part, name), (key, u, v))
    print("equal", equal, "of", len(rows[0]))
    for kind, n in kinds.most_common():
        print(n, *kind, *samples[kind], sep=" | ")

main()
