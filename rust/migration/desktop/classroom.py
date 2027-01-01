"""Check both InDesign opens and compare a switch with a direct export of that edition."""
import argparse
import csv
from hashlib import sha256
from pathlib import Path
import sys
import unicodedata

import fitz


def rows(path):
    # ExtendScript on macOS writes CR. Some story contents include controls
    # that str.splitlines would also treat as record separators.
    with path.open(encoding="utf-8-sig") as file:
        return [line.rstrip("\n").split("\t") for line in file]


def check(ok, path, detail):
    if not ok:
        raise ValueError(f"{path} — {detail}")


def counts(values, path, pages):
    check(len(values) == 10, path, values)
    total, _, _, _, _, _, _, stories, cells, missing = map(int, values)
    check(total == pages and not (stories or cells or missing), path, values)


def report(folder, name, edit, active=False):
    path = folder / "report.tsv"
    records = rows(path)
    check(records[0][0] == "InDesign", path, "missing version")
    presets, files = set(), {}
    pages = 2 if active else 3
    for role in ("student", "teacher"):
        filename = f"{role}-{name}.idml"
        found = [record[1:] for record in records if record[0] == filename]
        check(len(found) == 1, path, f"expected one record for {filename}")
        values = found[0]
        counts(values[:10], filename, pages)
        check(values[:10] == values[10:], filename, "counts changed after reopening")
        switches = []
        for stage in ("first", "second"):
            proof = folder / "roundtrip" / f"{filename}.{stage}.tsv"
            data = rows(proof)
            for kind, count in (("switch", int(not active)), ("preset", 1), ("edit", int(edit))):
                check(sum(r[0] == kind for r in data) == count, proof, f"expected {count} {kind}")
            for r in data:
                if r[0] == "switch":
                    counts(r[1:], proof, pages)
                    switches.append(r[1:])
                elif r[0] == "edit":
                    check(int(r[2]) == int(r[1]) + 1, proof, "edit failed")
                elif r[0] == "preset":
                    presets.add(r[1])
        digest = sha256((folder / "input" / filename).read_bytes()).hexdigest()
        files[role] = (digest, values[:10], switches)
    check(len(presets) == 1, path, "inconsistent PDF presets")
    return (records[0][1], presets.pop()), files


def extract(page):
    return "".join(unicodedata.normalize("NFC", page.get_text()).replace("\ufeff", "").split())


def glyphs(page):
    for span in page.get_texttrace():
        for code, _, (x, y), _ in span["chars"]:
            yield (code, span["font"], span["size"], x, y)


def drift(before, after, path):
    # Never round away a changed pixel. In measurement mode keep the
    # original pixel count and measure the largest change of glyph origin.
    a, b = list(glyphs(before)), list(glyphs(after))
    check([g[:3] for g in a] == [g[:3] for g in b], path, "glyph text, face or size changed")
    return max((abs(l[i] - r[i]) for l, r in zip(a, b) for i in (3, 4)), default=0)


def compare(original, candidate, language, teacher, *, active=False, measure=False):
    label, expected, answer = {
        "es": ("profesor", 6, "másdensa"),
        "en": ("teacher", 4, "denser"),
    }[language]
    changes = []
    with fitz.open(original) as before, fitz.open(candidate) as after:
        pages = 2 if active else 3
        check(len(before) == len(after) == pages, candidate, "page count")
        text = list(map(extract, after))
        check("".join(text).lower().count(label) == (expected - active if teacher else 0), candidate, "edition")
        # English page one uses 'denser' in the lesson for both audiences.
        check(text[1].lower().count(answer) == int(teacher), candidate, "exercise answer on page two")
        for i, (left, right) in enumerate(zip(before, after), 1):
            check(extract(left) == text[i - 1], candidate, f"text on page {i} differs from {original}")
            a, b = (page.get_pixmap(dpi=144, colorspace=fitz.csRGB, alpha=False) for page in (left, right))
            check(a.irect == b.irect, candidate, f"page size on page {i}")
            if a.samples_mv != b.samples_mv:
                check(measure, candidate, f"ink on page {i} differs from {original}")
                x, y = a.samples_mv, b.samples_mv
                count = sum(x[j:j+3] != y[j:j+3] for j in range(0, len(x), 3))
                changes.append(f"{i}/{count}/{drift(left, right, candidate):.8f}")
        return ";".join(changes) or "="


def proof(folder, role, name, stage="first", switch=False):
    suffix = ".switched" if switch else ""
    return folder / "roundtrip" / f"{role}-{name}.idml.{stage}{suffix}.pdf"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("control", type=Path, help="directory with independent unswitched proofs")
    parser.add_argument("candidate", type=Path, help="directory with both switches and both opens")
    parser.add_argument("--control-name", default="all")
    parser.add_argument("--candidate-name", default="objects")
    parser.add_argument("--language", choices=("es", "en"), required=True)
    parser.add_argument("--without-edit", action="store_true", help="for export-only desktop runs")
    parser.add_argument("--active-name", help="also check the two one-edition deliveries")
    parser.add_argument("--reflow-name", help="check the two unswitched reflow proofs against NAME-control")
    parser.add_argument("--measure", action="store_true",
                        help="report changes from the old writer in TSV. Switches and reopens must still match exactly")
    args = parser.parse_args()
    edit = not args.without_edit
    version, previous = report(args.control, args.control_name, edit)
    current, files = report(args.candidate, args.candidate_name, edit)
    check(version == current, args.candidate, "InDesign version or PDF preset differs")
    output = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    if args.measure:
        output.writerow(["InDesign", "preset", "language", "mode", "edition", "originalSHA256", "inputSHA256",
                         "pages", "stories", "characters", "frames", "tables", "links", "graphics", "oversetStories",
                         "oversetCells", "missingFonts", "switchChars", "edits", "oldInkPage/pixels/maxDeltaPt"])

    def record(mode, role, old, new, delta):
        if args.measure:
            digest, values, switches = new
            output.writerow([*version, args.language, mode, role, old[0] if old else "-", digest, *values,
                             "/".join(s[2] for s in switches) or "-", 2 if edit else 0, delta])

    for role, other in (("student", "teacher"), ("teacher", "student")):
        options = (args.language, role == "teacher")
        # Adobe's rewrite of the old control itself moved ink (#2843).
        # Only its first unswitched open is an independent visual control.
        original = proof(args.control, role, args.control_name)
        direct = proof(args.candidate, role, args.candidate_name)
        delta = compare(original, direct, *options, measure=args.measure)
        for stage in ("first", "second"):
            if stage == "second":
                compare(direct, proof(args.candidate, role, args.candidate_name, stage), *options)
            compare(direct, proof(args.candidate, other, args.candidate_name, stage, True), *options)
        check(files[role][2][0] == files[role][2][1], role, "switch counts changed after reopening")
        record("master", role, previous[role], files[role], delta)
    for mode, name in (("active", args.active_name), ("reflow", args.reflow_name)):
        if not name:
            continue
        active = mode == "active"
        actual, files = report(args.candidate, name, edit, active)
        check(version == actual, name, "InDesign version or PDF preset differs")
        if not active:
            control, previous = report(args.candidate, name + "-control", edit)
            check(version == control, name, "reflow control version or preset differs")
        for role in ("student", "teacher"):
            direct = proof(args.candidate, role, name)
            compare(direct, proof(args.candidate, role, name, "second"), args.language, role == "teacher", active=active)
            if not active:
                # A reflow export warns that answers are fixed. Its switched
                # output is deliberately outside the two-edition comparison.
                compare(proof(args.candidate, role, name + "-control"), direct, args.language, role == "teacher")
            record(mode, role, None if active else previous[role], files[role], "-" if active else "=")
    if not args.measure:
        print(f"InDesign {version[0]} {version[1]} {args.language} — 24 master pages agree in text and RGB at 144 dpi")


if __name__ == "__main__":
    main()
