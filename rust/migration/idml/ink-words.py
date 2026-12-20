"""Check the frozen finite vocabulary used to port the 1.x ink recognizer."""
import ast
import itertools
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[3]
TARGET = ROOT / "rust/crates/engine/src/publication/ink/words.rs"
CODES = {"80[1-9] ?[cu]", "81[0-4] ?[cu]", "87[1-7] ?[cu]", "8[0-9]{3} ?[cu]", "10[0-9]{3} ?[cu]"}


def words(raw):
    return ast.literal_eval("[" + re.sub(r"//[^\n]*", "", raw) + "]")


def expand(s):
    if s in CODES:
        return []
    parts = []
    pos = 0
    while pos < len(s):
        if s.startswith(r"\p{L}*", pos):
            assert s[pos:] == r"\p{L}*"
            parts.append(["*"])
            break
        if s.startswith("(?:", pos):
            end = s.index(")", pos)
            options = s[pos+3:end].split("|")
            pos = end + 1
        elif s[pos] == "[":
            end = s.index("]", pos)
            options = list(s[pos+1:end])
            pos = end + 1
        else:
            assert s[pos] not in "{}?*()+\\|", s
            options = [s[pos]]
            pos += 1
        if s[pos:pos+1] == "?":
            options.append("")
            pos += 1
        parts.append(options)
    return ["".join(w) for w in itertools.product(*parts)]


def emit(k, patterns, any_pos):
    forms = {v for s in patterns for v in expand(s)}
    fields = [sorted(s for s in forms if not s.endswith("*")),
              sorted(s[:-1] for s in forms if s.endswith("*")), any_pos]
    out = f'#[rustfmt::skip]\npub(super) const {k.upper()}: super::Terms = super::Terms {{\n'
    for name, values in zip(("whole", "prefix", "anywhere"), fields):
        out += f"    {name}: &" + json.dumps(values, ensure_ascii=False) + ",\n"
    return out + "};\n"


def make():
    ts = (ROOT / "packages/postext/src/color/finishes.ts").read_text()
    spec = (ROOT / "packages/postext-idml/src/model/specialInks.ts").read_text()
    groups = re.findall(r"\['(\w+)', \[\s*wholeWords\(\[(.*?)\]\),\s*anywhere\(\[(.*?)\]\)", ts, re.S)
    assert len(groups) == 9
    out = "// Derived from the 1.x ink and die-line vocabulary by migration/idml/ink-words.py.\n"
    seen = set()
    for k, whole, free in groups:
        terms = words(whole)
        seen.update(set(terms) & CODES)
        out += emit(k, terms, words(free))
    assert seen == CODES
    whole = re.search(r"const DIE_WORDS = \[(.*?)\];", spec, re.S).group(1)
    free = re.search(r"const DIE_ANYWHERE = /(.*?)/u;", spec).group(1)
    return out + emit("DIE", words(whole), free.split("|"))


if __name__ == "__main__":
    data = make()
    if sys.argv[1:] == ["--stdout"]:
        print(data, end="")
    elif data != TARGET.read_text():
        raise SystemExit("Ink terms have changed. Review the vocabulary and code ranges.")
