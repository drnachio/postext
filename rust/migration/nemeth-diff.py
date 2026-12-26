"""Explain every difference from the 1.x Nemeth cells, or fail.

Usage: nemeth-diff.py REFERENCE NATIVE LEDGER [--record]

REFERENCE and NATIVE are the records of math-host.mjs and math_probe.
LEDGER keeps the cells of both sides of each accepted difference with the
rules of the Nemeth Code 2022 that decide it. A changed or new difference
is unexplained. With --record the ledger is written again. Even then each
difference needs a rule: a class below that makes both sides equal, or
a formula decided by itself in CASES. No transcriber reviewed the classes.
"""
import hashlib
import itertools
import json
import re
import sys

FUNCTIONS = r"(SEN|TG|ARCTG|ARGMAX|COS\^-1|TAN\^-1)"
TEXT = r"\\text"
ANY = ""


def drop(pattern, to=""):
    return lambda s: re.sub(pattern, to, s)


def swap(*pairs):
    def apply(s):
        for old, new in pairs:
            s = s.replace(old, new)
        return s
    return apply


def modified(s):
    """The signs of a modified expression, whatever their order."""
    s = swap(("----", ":"), ("-", ":"), ("@,:", "@:"), ("<", "%"))(s)
    return "".join(sorted(re.sub(r'["\] ]', "", s)))


def chemical(s):
    s = re.sub(r",,([A-Z]+)", lambda m: "".join("," + c for c in m[1]), s.replace("$333O", ""))
    return re.sub(r'[;" ]', "", s)


def units(s):
    s = re.sub(r" ?\* ?", "*", swap(("@]", "^"), ("@*", "*"))(s))
    s = re.sub(r"(?<=[\d)\]\\#\"A-Z4])(?: |\*)?;?(?=\[?;?[A-Z,])", "", s)
    s = re.sub(r"(?<=[A-Z4]) (?=[-+\"&\[\d#])", "", s)
    return re.sub(r"([\[?/*(]);(?=[,A-Z])|;(?=,[A-Z])", r"\1", s)


# Name, rules, the TeX it applies to, what 1.x does, and a form in which
# both sides are the same. They apply in this order.
CLASSES = [
    ("lost-sign", "15.13, 15.16.2, 23.1", ANY, "drops the product, two dots, the inverted caret or a parallel sign",
     swap((".,P%", "%"), ("$L", ""), ("<**]", "<]"), ("<_%]", "<]"))),
    ("cyrillic", "6.1.3, 6.2.3", ANY, "drops Cyrillic letters", drop(r"(@@,?:?[^@ ])+")),
    ("chemistry", "14.6c, 22.5.3 and the chemistry code", r"\\ce\{",
     "writes no arrow, and an indicator before each count",
     chemical),
    ("signs", "Rule 21, 22.5.2", ANY, "uses another sign for a double arrow, harpoons or a proportion",
     swap(("$33OO", "$77O"), ("$[[33OO", "$[77O"), ("$33@O$@[33", "$33@O$,[33"))),
    ("typeform", "6.2.1, 7.2.1", ANY, "writes barred letters as script, or Fraktur with a letter indicator",
     swap(("@;,", ",_;,"), ("_;,R", "_,R"))),
    ("system", "19.6", r"\\begin", "drops the brace of the rows, or ends the last one with dot 5",
     lambda s: re.sub(r"\"(?=_4$|$| )", "", s.replace(".,(", ""))),
    ("function", "18.4.1", ANY, "leaves no space after a function name of another language",
     drop(FUNCTIONS + r"\"? ?(?=[^ ])", r"\1 ")),
    ("log-base", "14.6c", r"log", "writes the level of a numeric subscript of a function name",
     drop(r"LOG;(\d+)\" ?", r"LOG\1 ")),
    ("text-number", "3.2.3, 8.2.2", TEXT, "reads a period of a text as the digit 4",
     drop(r"(?<=\d)[4.](?=\d)|_4|(?:(?<=[A-Z\")])|(?<=[A-Z\d\"]#))4(?=$|\.K|[ ^)@/#])|(?<=\d)4$")),
    ("text-comma", "8.6, 10.4", TEXT, "writes the mathematical comma after a word or an abbreviation",
     drop(r"(?<=[A-Z])(?<!@S)1(?= |$)", ",")),
    ("decimal-comma", "3.2.1, 3.4", r"\{,\}", "writes a decimal comma as the comma of a list",
     drop(r"(\d)(?:, #?|\[)(?=\d)", r"\1,")),
    ("unit", "10.1.1, 10.3, 10.6.1, 20.1.1", r"\\text|\\mathrm",
     "leaves a unit unspaced, or puts a sign of multiplication that is not in print", units),
    ("contracted-comma", "14.7", ANY, "writes the baseline comma inside a script", lambda s: re.sub(r"[;^]?\[", ", ", s)),
    ("second-order", "14.6b", ANY, "drops the level of a numeric subscript inside a script",
     drop(r"\^;(\d)\^?|;(?=\))", r"\1")),
    ("level", "14.8.7, 14.9.1, 14.9.5, 14.11.1, 23.10", ANY,
     "returns to the baseline where it need not, or does not return before a closing sign", drop('"')),
    ("ellipsis", "3.2.3, 20.1.1c", ANY, "leaves an ellipsis unspaced", drop(r" ?''' ?", "'''")),
    ("numeric-indicator", "3.3.1, 3.4.1, 3.5", ANY, "misses a numeric indicator, or writes one inside a list",
     drop(r"#(?=\.?\d)")),
    ("blank", "20.1.2, 21.13", ANY, "spaces a sign of operation, or not a comparison",
     lambda s: re.sub(r" ?(\.K|@:@:|@?\*|\"K|_/|--|\)|\?|/) ?", r"\1", re.sub(r" +", " ", s)).strip()),
    ("modifiers", "15.2 to 15.4, 19.2", r"\\(under|over|wide|xright)",
     "takes another sign or order for a modifier", modified),
]
# Notation with no sign in the code.
CASES = {
    r"\breve{y}": ("no-sign", "Rule 15 has no breve. 1.x drops it. The whole TeX is kept with a warning"),
    r"\mathtt{abc}": ("no-sign", "Rule 7 has no monospaced type. 1.x drops it. The whole TeX is kept with a warning"),
}


def equal(a, b, classes):
    for _, _, _, _, same in classes:
        a, b = same(a), same(b)
    return a == b


def explain(reference, native, tex):
    """The classes that are all needed to make both sides equal."""
    if tex in CASES or native is None:
        return [CASES[tex][0]] if tex in CASES and native is None else None
    needed = [c for c in CLASSES if re.search(c[2], tex)]
    if not equal(reference or "", native, needed):
        return None
    for c in list(needed):
        fewer = [n for n in needed if n is not c]
        if equal(reference or "", native, fewer):
            needed = fewer
    return [c[0] for c in needed]


def main():
    reference, native, ledger = sys.argv[1:4]
    accepted = {} if "--record" in sys.argv else {e["sha256"]: e for e in json.load(open(ledger))["differences"]}
    entries, unexplained, total, different, uses = {}, [], 0, 0, 0
    with open(reference) as old, open(native) as new:
        for x, y in itertools.zip_longest(old, new):
            a, b = json.loads(x), json.loads(y)
            if any(a[k] != b[k] for k in ("tex", "display")):
                raise SystemExit("different input order")
            total += 1
            if a["braille"] == b["braille"]:
                continue
            different += 1
            uses += a["occurrences"]
            key = hashlib.sha256(f"{a['display']}\n{a['tex']}".encode()).hexdigest()
            entry = dict(sha256=key, uses=a["occurrences"], reference=a["ascii"], native=b["ascii"])
            if "--record" in sys.argv:
                entry["rules"] = explain(a["ascii"], b["ascii"], a["tex"])
                known = entry["rules"]
            else:
                known = key in accepted and all(accepted[key][k] == entry[k] for k in ("reference", "native"))
            if known:
                entries[key] = entry
            else:
                unexplained.append((a["tex"], a["ascii"], b["ascii"]))
    for tex, a, b in unexplained:
        print(f"{tex}\n  1.x    {a}\n  native {b}")
    if "--record" in sys.argv and not unexplained:
        counts = {}
        for e in entries.values():
            for name in e["rules"]:
                counts[name] = counts.get(name, 0) + 1
        classes = {n: dict(rules=r, reference=t, count=counts.get(n, 0)) for n, r, _, t, _ in CLASSES}
        classes["no-sign"] = dict(rules="7, 15", reference="drops the mark or the typeform", count=counts.get("no-sign", 0))
        with open(ledger, "w") as out:
            json.dump(dict(review="not reviewed by a certified transcriber", expressions=total, classes=classes,
                           differences=list(entries.values())), out, ensure_ascii=False, indent=1)
            out.write("\n")
    print(json.dumps(dict(expressions=total, equal=total - different, different=different,
                          formulas=len(entries), uses=uses, unexplained=len(unexplained))))
    raise SystemExit(bool(unexplained))


if __name__ == "__main__":
    main()
