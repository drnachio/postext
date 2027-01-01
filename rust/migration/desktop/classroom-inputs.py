"""Reproduce the two-language classroom IDML inputs and check the archive bodies."""
import argparse
import csv
from hashlib import sha256
import os
from pathlib import Path
import re
import subprocess
import unicodedata
from xml.etree import ElementTree
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
RECORD = HERE.parent / "results/validators/desktop/classroom.tsv"
LESSON = "teacher-and-student-textbook"
BOOK = HERE.parents[2] / "apps/web/public/cookbook" / LESSON


def inputs(path, original):
    digests = {}
    with path.open(encoding="utf-8", newline="") as file:
        for record in csv.DictReader(file, delimiter="\t"):
            key = record["language"], record["mode"], record["edition"]
            digest = record["originalSHA256" if original else "inputSHA256"]
            if not re.fullmatch("[0-9a-f]{64}", digest):
                if original and key[1] == "active" and digest == "-":
                    continue
                raise ValueError(f"{key} — no SHA-256")
            if digests.setdefault(key, digest) != digest:
                raise ValueError(f"{key} — desktop inputs differ")
    keys = {(language, mode, edition)
            for language in ("es", "en")
            for mode in ("master", "reflow", "active")
            for edition in ("student", "teacher")
            if not (mode == "active" and original or mode == "reflow" and language == "en")}
    if digests.keys() != keys:
        raise ValueError(f"unmatched proofs — {keys ^ digests.keys()}")
    return digests


def inspect(path, language, edition, mode):
    with ZipFile(path) as book:
        design = ElementTree.fromstring(book.read("designmap.xml"))
        stories = [ElementTree.fromstring(book.read(n)) for n in book.namelist()
                   if n.startswith("Stories/Story_") and n.endswith(".xml")]
    if not stories:
        raise ValueError(f"{path} — no stories")
    hidden = sum(1 for story in stories for _ in story.iter("HiddenText"))
    marked = any("AppliedConditions" in element.attrib for story in stories for element in story.iter())
    if mode == "active":
        if hidden or marked or any(True for _ in design.iter("Condition")):
            raise ValueError(f"{path} — conditional content in an active delivery")
    elif not hidden or not marked or len(list(design.iter("Condition"))) != 2:
        raise ValueError(f"{path} — missing edition controls")
    # Include hidden ranges and anchored stories. The English lesson uses
    # "denser" twice before the exercise, independently of its key.
    raw = "".join(c.text or "" for story in stories for c in story.iter("Content"))
    text = "".join(unicodedata.normalize("NFC", raw).lower().split())
    label, answer, shared = ("profesor", "másdensa", 0) if language == "es" else ("teacher", "denser", 2)
    if mode == "active" and (label in text) != (edition == "teacher"):
        raise ValueError(f"{path} — wrong edition in active delivery")
    if text.count(answer) != shared + int(mode == "master" or edition == "teacher"):
        raise ValueError(f"{path} — wrong answer count in stories")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("fonts", type=Path, help="directory with the five static faces, including both Serif OTFs")
    parser.add_argument("destination", type=Path, help="fresh proof directory")
    parser.add_argument("--original", action="store_true", help="use the independent e9f3194751 control executable")
    parser.add_argument("--source", type=Path, default=BOOK, help="directory with the es and en projects")
    parser.add_argument("--record", type=Path, default=RECORD)
    args = parser.parse_args()
    exe = args.executable.resolve(strict=True)
    fonts = args.fonts.resolve(strict=True)
    plans = inputs(args.record, args.original)
    dest = args.destination.resolve() / "input"
    dest.parent.mkdir(parents=True)
    dest.mkdir()
    for (language, mode, edition), digest in sorted(plans.items()):
        project = (args.source / language / (LESSON + ".postext")).resolve(strict=True)
        suffix = {"master": language, "active": language + "-active", "reflow": "flow"}[mode]
        path = dest / f"{edition}-{suffix}.idml"
        conditions = "active" if mode == "active" else "all"
        command = [exe, "idml", project, "--variant", edition, "--conditions", conditions,
                   "--font-dir", fonts, "--offline", "-o", path]
        command.extend(["--lines", "reflow"] if mode == "reflow" else ["--fonts"])
        run = subprocess.run(command, env={**os.environ, "PATH": ""}, stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT, encoding="utf-8", errors="replace")
        if run.returncode:
            raise ValueError(f"{path} — {run.stdout}")
        actual = sha256(path.read_bytes()).hexdigest()
        if actual != digest:
            raise ValueError(f"{path} — {actual} differs from {digest}")
        if not args.original:
            warnings = set(re.findall(r"^warning ([^:]+):", run.stdout, flags=re.MULTILINE))
            expected = {"master": {"exercise.hiddenAnswers"}, "active": {"variable.byAxis"},
                        "reflow": {"exercise.byAudience", "variable.byAxis"}}[mode]
            if warnings != expected:
                raise ValueError(f"{path} — {warnings} differs from {expected}")
            inspect(path, language, edition, mode)
        print(f"{actual}  {path.name}")


if __name__ == "__main__":
    main()
