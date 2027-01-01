"""Independent, uncontracted literary braille checks with Liblouis. No Nemeth certification."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree

TABLES = {"ueb": "en-ueb-g1.ctb", "es": "es-g1.ctb", "fr": "fr-bfu-comp6.utb"}
COMMON = [
    "abcdefghijklmnopqrstuvwxyz", "ABCDEFGHIJKLMNOPQRSTUVWXYZ", "0123456789",
    "Abcd", "Title Case", "ABC def", "aBcd", "ABCd", "AB12", "La casa 123",
    "1a", "1j", "1k", "1A", "3.14", "3,14", "10 000", "10-20",
    "abc, def.", "abc: def", "abc; def", "abc-def", "abc?", "abc!", "abc (def)",
    "a b c", "1 2 3", "a1b2c3", "123, 456.", "1.2.3", "I am 42.",
]
SAMPLES = {
    "ueb": ["The red fox jumps.", "Books for all", "Go to page 42.", "John's book.", "A to Z", "café", "Good morning!", "It's 12:30.", "She paid $5."],
    "es": ["áéíóúüñ", "ÁÉÍÓÚÜÑ", "Día de lluvia.", "En el año 2026.", "El pingüino azul.", "¿Qué tal?", "¡Buenos días!", "España", "Llegó a las 12:30.", "234ae", "234a5", "b1d4", "3b2c3", "2á", "(34ab)"],
    "fr": ["àâæçéèêëîïôœùûü", "ÀÂÆÇÉÈÊËÎÏÔŒÙÛÜ", "Une école à Lyon.", "La façade.", "Le garçon a 12 ans.", "C'est la vie.", "Où est la gare ?", "élève", "Numéro 42.", "18h30", "4x4", "31/12/2003", "AB5XXw10Z", "88Haüy", "1â2", "UN DEUX TROIS QUATRE", "HCl", "ÉTÉ!", "L'EUROPE", "cæcum Æ"],
}


# Braille ASCII indexed by the six-dot bit mask, starting at U+2800.
# Check both encodings independently of the Postext package.
BRF = " A1B'K2L@CIF/MSP\"E3H9O6R^DJG>NTQ,*5<-U8V.%[$+X!&;:4\\0Z7(_?W]#Y)="

# (Liblouis 3.40.0 BRF, national-code BRF). Lock both sides. A difference
# changing, vanishing or appearing elsewhere calls for a fresh review.
REVIEWED = {
    "ueb": {},
    "es": {
        # CBE B 2 §§7 and 7.1. Mark each capital separately.
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ": ("..ABCDEFGHIJKLMNOPQRSTUVWXYZ", ".A.B.C.D.E.F.G.H.I.J.K.L.M.N.O.P.Q.R.S.T.U.V.W.X.Y.Z"),
        "ABC def": ("..ABC DEF", ".A.B.C DEF"),
        "AB12": ("..AB#AB", ".A.B#AB"),
        "ÁÉÍÓÚÜÑ": (r"..(!/+)\]", r".(.!./.+.).\.]"),
        # §8.2. Prefix even the first letter in a numeric expression.
        "a1b2c3": ('A#A"BB"CC', '#"AA"BB"CC'),
        "b1d4": ('B#A"DD', '#"BA"DD'),
    },
    "fr": {
        # CBFU §§1.2 c and 2.1 c. Individual indicators in mixed runs.
        "ABCd": ("..ABC,'D", ".A.B.CD"),
        "HCl": ("..HC,'L", ".H.CL"),
        "AB12": ("..AB,*<", ".A.B,*<"),
        # §§1.2 b–c. A letter alone does not end the Antoine sequence.
        "a1b2c3": ("A,*B,<C,%", "A,*B<C%"),
        "18h30": (r",*\H,%#", r",*\H%#"),
        "4x4": (",?X,?", ",?X?"),
        "AB5XXw10Z": ("..AB,:..XX,'W,*#.Z", ".A.B,:.X.XW*#.Z"),
        # §1.7. Restore the base value before letters that could be digits.
        "88Haüy": (r",\\.HA\Y", r",\\;.HA\Y"),
        "1â2": (",**,<", ",*;*,<"),
        # §2.1 b. Mark the beginning and the last word of the passage.
        "UN DEUX TROIS QUATRE": ("..UN ..DEUX ..TROIS ..QUATRE", "3.UN DEUX TROIS .QUATRE"),
    },
}


def ascii_of(cells):
    if any(not 0x2800 <= ord(ch) <= 0x283f for ch in cells):
        raise ValueError(f"expected only six-dot cells in {cells!r}")
    return "".join(BRF[ord(ch) - 0x2800] for ch in cells)


def translate(program, display, table, texts):
    result = subprocess.run([program, f"{display},{table}"], input="\n".join(texts) + "\n",
                            encoding="utf-8", stdout=subprocess.PIPE, check=True)
    lines = result.stdout.splitlines()
    if len(lines) != len(texts):
        raise ValueError(f"{table} — unexpected line count")
    return lines


def rows(exe, folder, code, text):
    source = folder / "case.md"
    source.write_bytes((text + "\n").encode())
    data = {}
    for fmt in ("pef", "brf"):
        output = folder / f"case.{fmt}"
        result = subprocess.run([exe, "brf", source, "--format", fmt, "--code", code, "--grade", "1", "--cells", "80",
                                 "--lines", "16", "--offline", "-o", output],
                                env={**os.environ, "SOURCE_DATE_EPOCH": "0", "PATH": ""},
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        if result.returncode:
            raise ValueError(result.stdout.decode("utf-8", "replace"))
        data[fmt] = output.read_bytes()
        output.unlink()
    pages = ElementTree.fromstring(data["pef"]).findall(".//{*}page")
    brf = data["brf"].split(b"\f")
    if len(pages) != 2 or len(brf) != 3 or brf[-1]:
        raise ValueError(f"{code} {text} — expected two complete pages")
    pef = [item.text or "" for item in pages[1].findall("{*}row")]
    ascii_rows = brf[1].decode("ascii").split("\r\n")
    if (len(pef) != 16 or len(ascii_rows) != 17 or any(pef[1:-1]) or any(ascii_rows[1:-2])
            or ascii_rows[-1] or not pef[0].startswith("⠀⠀") or not ascii_rows[0].startswith("  ")):
        raise ValueError(f"{code} {text} — check indentation or line breaks")
    return pef[0][2:], ascii_rows[0][2:]


# Reproduce decision 586 against the corrected TypeScript comparison writer.
# Each replacement applies to complete BRF words in a named fixture.
WORD_CHANGES = {
    ("es", "A1abc"): ('.A#A"ABC', '.A#A"A"B"C', 6),
    ("fr", "/"): ("_/", "/", 2),
    ("fr", "Æ"): (".", ".>", 2),
    ("fr", "æ"): ("", ">", 2),
    ("fr", "NFC"): (".N.F.C", "..NFC", 6),
    ("fr", "1,2.4e"): (",*1<4,?E", ",*1<4?E", 6),
    ("fr", "9:05"): (",[3,#:", ",[3#:", 6),
    ("fr", "WHY"): (".W.H.Y", "..WHY", 6),
}
TIMES = {",*]3,##": ",*]3##", ",<*3,%#": ",<*3%#"}
BOOK_CHANGES = {
    ("es", "capital"): {'#B"A#B"A#C\'': '#B"AB"AC\''},
    ("fr", "capital"): {
        ".U.S.A": "..USA", ".U.S.A4": "3.USA4", ".A4": "A4", ".X.Y.Z": "XYZ",
        ".A": "A", ".B": "B", ",*?4,:1#*A": ",*?4:1#*A", ",<A,<A,%4": ",<A<A%4",
    },
    ("fr", "code"): {"_/_/": "//"},
    ("fr", "table"): TIMES,
    ("fr", "grade"): {"8.W.I.T.H60": "8..WITH60"},
    ("fr", "book"): {",*4,*4": ",*4*4", ",*4,*3": ",*4*3", ",<4,*": ",<4*", ",<4,*3": ",<4*3", **TIMES},
}


def page_structure(book):
    doc = ElementTree.fromstring(book["pef"])
    encoded = []
    for page in doc.findall(".//{*}page"):
        for row in page.findall("{*}row"):
            encoded.append(ascii_of(row.text or "").rstrip() + "\r\n")
            row.text = None
        encoded.append("\f")
    if "".join(encoded) != book["brf"]:
        raise ValueError("the rows in BRF and PEF disagree")
    return ElementTree.tostring(doc)


# The npm package omitted the referenced figure and table. Each entry
# gives the page counts before and after the fix, then both insertions
# with their offsets in the original BRF (excluding page numbers).
LANTERN = {
    ("ueb", 1, 40): (3, 5, 55, 200,
        "@.<,FIGURE #A4A3 ,THE LANTERN BY THE DOOR4@.>",
        ",TABLE #B4A3 ,WHEN THE LANTERN WAS LIT4 ,WINTER ,LIT AT3 #AG3#JJ ,SUMMER ,LIT AT3 #BA3#CJ"),
    ("ueb", 2, 40): (3, 4, 55, 200,
        "@.<,FIGURE #A4A3 ,! LANTERN BY ! DOOR4@.>",
        ",TABLE #B4A3 ,WHEN ! LANTERN WAS LIT4 ,WINTER ,LIT AT3 #AG3#JJ ,SUMMER ,LIT AT3 #BA3#CJ"),
    ("es", 1, 40): (3, 5, 55, 200,
        "<.FIGURE #A'A3 .THE LANTERN BY THE DOOR'>",
        ".TABLE #B'A3 .WHEN THE LANTERN WAS LIT' .WINTER .LIT AT3 #AG3#JJ .SUMMER .LIT AT3 #BA3#CJ"),
    ("fr", 1, 40): (3, 5, 55, 200,
        "8.FIGURE ,*4,*3 .THE LANTERN BY THE DOOR40",
        ".TABLE ,<4,*3 .WHEN THE LANTERN WAS LIT4 .WINTER .LIT AT3 ,*]3,## .SUMMER .LIT AT3 ,<*3,%#"),
    ("ueb", 1, 10): (47, 54, 60, 208,
        "@.<- ,FIGU- RE #A4A3 ,THE LANTE- RN BY THE DOOR4- @.>",
        ",TABLE #B4A3 ,WHEN THE LANTE- RN WAS LIT4 ,WINTER ,LIT AT3 #AG3#- JJ ,SUMMER ,LIT AT3 #BA3#- CJ"),
}


def lantern_words(book, pages):
    doc = ElementTree.fromstring(page_structure(book))
    settings = book["settings"]
    section = doc.find(".//{*}section")
    if len(section) != pages:
        raise ValueError("unexpected Lantern page count")
    for page in section:
        if len(page) != settings["linesPerPage"]:
            raise ValueError("unexpected Lantern page height")
    section.clear()
    fr = settings["code"] == "fr"
    words = []
    for i, page in enumerate(book.pop("brf").removesuffix("\f").split("\f"), start=1):
        lines = page.splitlines()
        folio = "," + "*<%?:"[i - 1] if fr else "#" + str(i).translate(str.maketrans("0123456789", "JABCDEFGHI"))
        if lines.pop().strip() != folio:
            raise ValueError(f"unexpected Lantern folio {i}")
        for line in lines:
            words.extend(line.split())
    book["pef"] = ElementTree.tostring(doc)
    return words


def review_published(published, checkout):
    seen = Counter()
    with published.open(encoding="utf-8") as before, checkout.open(encoding="utf-8") as after:
        for i, (line, reply) in enumerate(zip(before, after, strict=True), start=1):
            if line == reply:
                continue
            a, b = json.loads(line), json.loads(reply)
            old, new = a.pop("result"), b.pop("result")
            if a != b or a["key"] != "book" or a["options"]["path"] != "docs/examples/open-bundle/lantern.postext":
                raise ValueError((i, "unexpected change between npm and checkout"))
            settings = old["settings"]
            key = settings["code"], settings["grade"], settings["cellsPerLine"]
            n, m, first, second, caption, table = LANTERN[key]
            words = lantern_words(old, n)
            expected = words[:first] + caption.split() + words[first:second] + table.split() + words[second:]
            if lantern_words(new, m) != expected or old != new:
                raise ValueError((i, key, "unexpected Lantern content or metadata"))
            seen[key] += 1
    if seen != {k: 1 for k in LANTERN}:
        raise ValueError(("missing or repeated Lantern cases", seen))
    print("npm 1.149.1 to checkout — verified both additions in all five Lantern cases")


def review_records(reference, output):
    words, books = Counter(), Counter()
    cases = Counter()
    with reference.open(encoding="utf-8") as before, output.open(encoding="utf-8") as after:
        for i, (line, reply) in enumerate(zip(before, after, strict=True), start=1):
            case = json.loads(line)
            cases[case["test"]] += 1
            old = case["cells"] if case["test"] == "word" else case["result"]
            new = json.loads(reply)
            if old == new:
                continue
            if case["test"] == "word":
                parts = case["pieces"]
                sample = parts[0]["text"] if len(parts) == 1 else parts[1]["text"].removesuffix(" two of the very ")
                key = case["code"], sample
                a, b, _ = WORD_CHANGES[key]
                expected = (a, b) if len(parts) == 1 else tuple(
                    f".A {value} TWO OF THE VERY WORDS" + ("'" if key[0] == "es" else "4") for value in (a, b))
                if (ascii_of(old), ascii_of(new)) != expected:
                    raise ValueError((i, key, "unexpected signs"))
                words[key] += 1
                continue
            key = old["settings"]["code"], case["key"]
            changes = BOOK_CHANGES[key]
            if page_structure(old) != page_structure(new):
                raise ValueError((i, key, "different pages, dimensions or metadata"))
            if key == ("fr", "code"):
                old["warnings"][0]["message"] = old["warnings"][0]["message"].removesuffix(', "/" ×2')
            old.pop("pef")
            new.pop("pef")
            original, current = old.pop("brf"), new.pop("brf")
            if old != new:
                raise ValueError((i, key, "unexpected warning or settings"))
            for left, right in zip(original.split("\f"), current.split("\f"), strict=True):
                if [changes.get(s, s) for s in left.split()] != right.split():
                    raise ValueError((i, key, "unexpected content"))
            if not set(changes).issubset(original.split()):
                raise ValueError((i, key, "unused change"))
            books[key] += 1
    if (cases != {"word": 3240, "book": 125} or words != {k: v[2] for k, v in WORD_CHANGES.items()}
            or books != {k: 1 for k in BOOK_CHANGES}):
        raise ValueError((cases, words, books))
    print("Checkout to Rust — 36 of 3,240 translations and 6 of 125 books changed as reviewed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--translate", default="lou_translate")
    parser.add_argument("--records", type=Path, nargs=2, metavar=("CHECKOUT", "PROBE"))
    parser.add_argument("--published", type=Path, help="also check the npm 1.149.1 records against the checkout")
    args = parser.parse_args()
    if args.published:
        if not args.records:
            parser.error("--published requires --records CHECKOUT PROBE")
        review_published(args.published, args.records[0])
    if args.records:
        review_records(*args.records)
    exe = args.executable.resolve(strict=True)
    failures = 0
    with TemporaryDirectory() as name:
        for code, table in TABLES.items():
            texts = COMMON + SAMPLES[code]
            uni = translate(args.translate, "unicode.dis", table, texts)
            ascii_rows = translate(args.translate, "en-us-brf.dis", table, texts)
            reviewed, cells, errors = set(), 0, 0
            for text, pef, brf in zip(texts, uni, ascii_rows, strict=True):
                value, ascii_row = rows(exe, Path(name), code, text)
                if not pef or ascii_of(pef) != brf or ascii_of(value) != ascii_row:
                    raise ValueError(f"{code} {text!r} — missing control or BRF and PEF disagree")
                expected = REVIEWED[code].get(text)
                if expected:
                    reviewed.add(text)
                if (brf, ascii_row) != (expected or (brf, brf)):
                    print(code, repr(text), "Liblouis", repr(brf), "Postext", repr(ascii_row), "review", expected)
                    errors += 1
                cells += len(pef)
            if reviewed != REVIEWED[code].keys():
                raise ValueError(f"{code} — unexercised review decisions")
            print(f"{code} — {len(texts)} examples, {cells} control cells, {len(reviewed)} reviewed, {errors} unexpected")
            failures += errors
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
