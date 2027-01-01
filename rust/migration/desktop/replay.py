"""Recreate the Word and Acrobat inputs without looking up a desktop application."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import subprocess
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
RESULTS = HERE.parent / "results" / "validators" / "desktop"
SIGNALS = HERE.parents[2] / "apps" / "web" / "public" / "presets" / "senales"
PROFILES = {
    "ua1.pdf": ["--pdfua", "1"],
    "a2u.pdf": ["--pdfa", "2u"],
    "a4-ua2.pdf": ["--pdfa", "4", "--pdfua", "2"],
    "x4.pdf": ["--pdfx", "x4", "--profile", "fogra39"],
    "x1a-2003.pdf": ["--pdfx", "x1a", "--profile", "fogra39"],
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("output", type=Path, help="directory that does not exist yet")
    args = parser.parse_args()
    exe = args.executable.resolve(strict=True)
    dest = args.output.resolve()
    dest.mkdir(parents=True)
    (dest / "source").mkdir()
    # The reviewed source ends with a complete blank line. Use LF on every host.
    text = (HERE / "proof.md").read_text(encoding="utf-8").rstrip("\n") + "\n\n"
    (dest / "source/proof.md").write_bytes(text.encode("utf-8"))
    with ZipFile(dest / "senales-native.postext", "x") as book:
        for path in sorted(SIGNALS.rglob("*")):
            if path.is_file() and not path.match("layouts.*.json") and not path.name.startswith("."):
                book.write(path, path.relative_to(SIGNALS).as_posix())

    def check(file, digest, seconds, *command):
        print(file, flush=True)
        subprocess.run(
            [exe, *command, "-o", file], cwd=dest, check=True,
            env={**os.environ, "SOURCE_DATE_EPOCH": str(seconds)},
        )
        actual = hashlib.sha256((dest / file).read_bytes()).hexdigest()
        if actual != digest:
            raise SystemExit(f"{file} produced {actual}, expected {digest}")

    report = json.loads((RESULTS / "word.json").read_text(encoding="utf-8"))
    for doc in report["documents"]:
        file = doc["file"]
        if file.startswith("proof-"):
            variant = Path(file).stem[len("proof-"):]
            source = ["source/proof.md"]
        else:
            variant = "semantic" if file == "signals-review.docx" else "formatted"
            source = ["senales-native.postext", "-l", "es"]
        check(file, doc["sha256"], report["sourceDateEpoch"], "docx", *source, "--variant", variant)

    with (RESULTS / "acrobat.tsv").open(encoding="utf-8", newline="") as stream:
        profiles = list(csv.DictReader(stream, delimiter="\t"))
    if sorted(row["file"] for row in profiles) != sorted(PROFILES):
        raise SystemExit("missing, duplicate or unrecognized Acrobat input")
    for row in profiles:
        check(row["file"], row["sha256"], 0, "pdf", "source/proof.md", "--title", "Release proof",
              "--language", "en", *PROFILES[row["file"]])


if __name__ == "__main__":
    main()
