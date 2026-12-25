"""Write `crates/engine/data/effective.json`, the table of default settings.

    bun migration/config/effective.ts probe.json
    python3 migration/config/effective.py probe.json

The table has the sections of a configuration without settings, an entry of
each named list, the settings of an element of each kind, the ones that
follow another setting, and what each language changes.
"""
import json, pathlib, sys

probe = json.load(open(sys.argv[1]))
LISTS = [key for key, value in probe["entries"].items()
         if isinstance(value, list) and any(isinstance(e, dict) and e.get("id") == "zz" for e in value)]
FIELDS = {"bodyText": "fontFamily fontSize lineHeight color boldColor fontWeight boldFontWeight textAlign firstLineIndent",
          "headings": "fontFamily lineHeight color fontWeight textAlign"}
sources = [(probe["alt"][key][field], f"{key}.{field}") for key, fields in FIELDS.items() for field in fields.split()]
sources += [(value, f"page.margins.{side}") for side, value in probe["alt"]["page"]["margins"].items()]
follows = {}


def atom(value):
    return isinstance(value, dict) and ("hex" in value or {"value", "unit"} <= value.keys())


def follow(plain, other, path=""):
    if plain == other:
        return
    if isinstance(plain, dict) and isinstance(other, dict) and not atom(plain):
        for key in {**plain, **other}:
            follow(plain.get(key), other.get(key), f"{path}.{key}".strip("."))
    elif isinstance(plain, list) and isinstance(other, list) and len(plain) == len(other):
        for a, b in zip(plain, other):
            follow(a, b, path + "[]")
    elif path.split(".")[0] not in ("bodyText", "colorPalette", "page") and not (atom(other) and other.get("hex") == "#654321"):
        found = [source for value, source in sources if value == other and path != source]
        if found:
            follows.setdefault(path, found[0])
        else:
            print("not followed:", path, plain, other)


follow(probe["empty"], probe["alt"])
follow({k: probe["entries"][k][:1] for k in LISTS}, {k: probe["entriesAlt"][k][:1] for k in LISTS})
follows["calloutStyles[].body.hyphenation"] = "bodyText.hyphenation.enabled"

follows["parts.margins.mirror"] = "page.margins.mirror"


def link(node):
    """1.x gives these colours painted: say again where they come from."""
    if isinstance(node, list):
        [link(value) for value in node]
    elif isinstance(node, dict):
        if node.get("hex") == "#295AA3":
            node["paletteId"] = "main-color"
        [link(value) for value in node.values()]


link(probe["empty"]["exerciseStyles"])
link(probe["entries"]["exerciseStyles"])
entries = {}
for key in LISTS:
    entry = next(entry for entry in probe["entries"][key] if entry.get("id") == "zz")
    entries[key] = {field: value for field, value in entry.items() if field not in ("id", "name")}

OWN = ("kind", "id", "placement", "from", "to", "text", "content", "template", "src", "resourceId", "d")
elements = {}
for kind, element in probe["elements"].items():
    elements[kind] = {field: value for field, value in element.items() if field not in OWN}
    elements[kind]["placement"] = {k: v for k, v in element["placement"].items() if k != "anchor"}


def change(plain, other, path, out):
    if plain == other:
        return
    if isinstance(plain, dict) and isinstance(other, dict) and "hex" not in plain:
        for key in {**plain, **other}:
            change(plain.get(key), other.get(key), f"{path}.{key}".strip("."), out)
    elif isinstance(plain, list) and isinstance(other, list) and len(plain) == len(other) and all(isinstance(e, dict) and "id" in e for e in plain):
        for index, (a, b) in enumerate(zip(plain, other)):
            change(a, b, f"{path}[]" if len(plain) == 1 else f"{path}.{index}", out)
    else:
        out[path] = other


languages = {}
for language, settings in probe["languages"].items():
    skip = {"locale", "resourceTypes"}
    languages[language] = {}
    change({k: v for k, v in probe["empty"].items() if k not in skip}, {k: v for k, v in settings.items() if k not in skip}, "", languages[language])

table = {"sections": probe["empty"], "entries": entries, "elements": elements, "label": probe["label"], "follows": follows, "languages": languages}
target = pathlib.Path(__file__).parents[2] / "crates/engine/data/effective.json"
target.write_text(json.dumps(table, ensure_ascii=False, separators=(",", ":")) + "\n")
print(target.stat().st_size, "bytes")
