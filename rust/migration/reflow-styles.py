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
            "border-left": "none"}
INHERITED = ("font-family", "font-weight", "font-style", "letter-spacing", "word-spacing", "font-feature-settings")
SIDES = ("top", "right", "bottom", "left")

def epub(text):
    z = zipfile.ZipFile(io.BytesIO(base64.b64decode(text)))
    names = z.namelist()
    css = "\n".join(z.read(n).decode() for n in names if n.endswith(".css"))
    body = "\n".join(z.read(n).decode() for n in names if n.endswith(".xhtml") and "nav" not in n)
    return css, body

def value(v):
    v = v.strip().lower().replace('"', "'")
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
            m = SELECTOR.fullmatch(re.sub(r"\s*>\s*", ">", selector.strip()))
            if not m:
                continue
            for d in filter(None, (d.strip() for d in re.split(r";(?![^(]*\))", block))):
                name, v = d.split(":", 1)
                name, v = name.strip(), value(v)
                target = out[m[1], m[2].strip()]
                if name in ("margin", "padding", "border-radius"):
                    target.update({f"{name}-{i}": x for i, x in enumerate(spread(v))})
                elif name == "border":
                    target.update({f"border-{side}": v for side in SIDES})
                elif name in ("padding-left", "padding-right"):
                    target["padding-" + ("3" if name[-1] == "t" and "left" in name else "1")] = v
                else:
                    target[name] = v
    return out

def main():
    rows = [{r["key"]: r for r in map(json.loads, open(f))} for f in sys.argv[1:3]]
    equal, kinds, samples = 0, collections.Counter(), {}
    for key, old in rows[0].items():
        css, _ = epub(old["epub"])
        a, b = rules(css), rules(rows[1][key]["css"])
        # 1.x has one class for the title and the words of the tab.
        for (box, part) in list(a):
            if part == ">.pt-callout-title" and 'class="pt-callout-label"' in rows[1][key]["body"]:
                a[box, ">.pt-callout-label"] = a.pop((box, part))
                b.pop((box, part), None)
        diffs = []
        for part in sorted(a.keys() | b.keys()):
            x, y = a.get(part, {}), b.get(part, {})
            base = dict(DEFAULTS, **{"font-family": "'eb garamond',serif"})
            if part[1].startswith(">"):
                box = a.get((part[0], ""), {})
                base.update({k: box[k] for k in INHERITED if k in box})
            for name in sorted(x.keys() | y.keys()):
                u, v = x.get(name), y.get(name)
                if u != v and not (v is None and u == base.get(name)) and not (u is None and v == base.get(name)):
                    diffs.append((part[1], name, u, v))
        equal += not diffs
        for part, name, u, v in diffs:
            kinds[part, name] += 1
            samples.setdefault((part, name), (key, u, v))
    print("equal", equal, "of", len(rows[0]))
    for kind, n in kinds.most_common():
        print(n, *kind, *samples[kind], sep=" | ")

main()
