#!/usr/bin/env python3
"""Compare what the exports of the native command and of 1.x say (#2791).

  python3 rust/migration/export-diff.py FORMAT NATIVE OUT [options]

FORMAT is jats, bits, brf, docx, html, epub (printed pages), epub-flow,
idml or scorm. NATIVE is the
postext-native binary, and OUT a folder for the results. The books are
those of the Cookbook, without their covers and designs, and with
--presets those of apps/web/public/presets.

  --langs en,es    editions to take (default en,es; "all" for every one)
  --books REGEX    only books whose name (RECIPE-LANG) matches
  --limit N        only the first N books
  --old DIR        files of 1.x that are already made, as NAME.FORMAT.o
                   (default OUT). The missing ones are made there with bun
  --jobs N         books at once (default 3)
  --seconds N      time for one command (default 120)
  --show N         lines of each difference to print (default 0)

Each book is written as NAME.FORMAT.o (1.x) and NAME.FORMAT.n (native).
Text formats must have the same bytes. The others are read by their entry
in READERS, which turns a file into the lines that must agree; every
difference goes to NAME.FORMAT.diff. A new format is one more entry.
The last line is a JSON object with the counts, and the status is 1 when
a book differs. Every command runs in its own process group, which ends
with it.
"""
import argparse, difflib, io, json, os, re, signal, subprocess, sys, zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import reading_facts

ROOT = Path(__file__).resolve().parents[2]
BUN = os.environ.get("BUN", os.path.expanduser("~/.bun/bin/bun"))
OLD_CLI = ROOT / "packages/postext-cli/src/main.ts"


def lines(data):
    """The text as it is, one entry for each line."""
    return data.decode("utf-8", "replace").splitlines()


def markup(data):
    """XML or HTML with one element or text on each line."""
    text = re.sub(r">\s*<", ">\n<", data.decode("utf-8", "replace"))
    return [x.strip() for x in text.splitlines() if x.strip()]


def package(data):
    """The XML and HTML members of an archive, and the names of the others."""
    out = []
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        for name in sorted(z.namelist()):
            out.append(f"== {name}")
            if re.search(r"\.(xml|rels|x?html|opf|ncx)$", name):
                out += markup(z.read(name))
    return out


# Format: extension of its file, and the reader of what must agree.
READERS = {
    "jats": ("xml", lines),
    "bits": ("xml", lines),
    "brf": ("brf", lines),
    "html": ("html", reading_facts.pair),
    "docx": ("docx", package),
    "epub": ("epub", reading_facts.pair),
    "epub-flow": ("epub", reading_facts.pair),
    "idml": ("idml", package),
    "scorm": ("zip", package),
}
EXACT = {"jats", "bits", "brf"}
# Words of the command for a format that is an option of another one.
COMMANDS = {"epub-flow": ("epub", "--layout", "reflowable")}


def run(command, seconds):
    """Run in a process group of its own, and leave nothing of it alive."""
    p = subprocess.Popen(command, cwd=ROOT, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                         stderr=subprocess.PIPE, start_new_session=True)
    try:
        return p.communicate(timeout=seconds)[1]
    except subprocess.TimeoutExpired:
        return b"timeout"
    finally:
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
        p.wait()


def export(command, fmt, book, target, seconds):
    """Write one export, or ERR and the message of the command."""
    folder = target.with_name(target.name + ".tmp")
    folder.mkdir(parents=True, exist_ok=True)
    out = folder / f"book.{READERS[fmt][0]}"
    err = run([*command, *COMMANDS.get(fmt, (fmt,)), str(book), "-o", str(out), "--offline"], seconds)
    data = out.read_bytes() if out.exists() else b"ERR " + err[:300]
    target.write_bytes(data)
    for f in sorted(folder.rglob("*"), reverse=True):
        f.rmdir() if f.is_dir() else f.unlink()
    folder.rmdir()
    return data


def compare(name, book, a):
    old, new = a.old / f"{name}.{a.format}.o", a.out / f"{name}.{a.format}.n"
    x = old.read_bytes() if old.exists() else export([BUN, str(OLD_CLI)], a.format, book, old, a.seconds)
    y = export([a.native], a.format, book, new, a.seconds)
    diff = a.out / f"{name}.{a.format}.diff"
    diff.unlink(missing_ok=True)
    if x[:4] == b"ERR " or y[:4] == b"ERR ":
        return "neither" if x[:4] == y[:4] else "only native" if x[:4] == b"ERR " else "only 1.x", []
    if x == y:
        return "same", []
    read = READERS[a.format][1]
    sides = read(x, y, a.format) if read is reading_facts.pair else (read(x), read(y))
    d = list(difflib.unified_diff(*sides, "1.x", "native", lineterm="", n=2))
    if not d and a.format not in EXACT:
        return "same", []
    diff.write_text("\n".join(d) + "\n")
    return "different", d


def books(a):
    found = []
    for p in sorted((ROOT / "apps/web/public/cookbook").glob("*/*/*.postext")):
        if not re.search("cover|design", p.name):
            found.append((f"{p.parts[-3]}-{p.parts[-2]}", p.parts[-2], p))
    if a.presets:
        found = [(f"preset-{p.parent.name}", "", p.parent)
                 for p in sorted((ROOT / "apps/web/public/presets").glob("*/preset.json"))]
    langs = a.langs.split(",")
    keep = [(n, p) for n, lang, p in found if (a.presets or a.langs == "all" or lang in langs) and re.search(a.books, n)]
    return keep[: a.limit]


def main():
    q = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    q.add_argument("format", choices=READERS)
    q.add_argument("native")
    q.add_argument("out", type=Path)
    q.add_argument("--langs", default="en,es")
    q.add_argument("--books", default="")
    q.add_argument("--presets", action="store_true")
    q.add_argument("--limit", type=int)
    q.add_argument("--old", type=Path)
    q.add_argument("--jobs", type=int, default=3)
    q.add_argument("--seconds", type=float, default=120)
    q.add_argument("--show", type=int, default=0)
    a = q.parse_args()
    a.native, a.out = os.path.abspath(a.native), a.out.resolve()
    a.old = (a.old or a.out).resolve()
    for d in (a.out, a.old):
        d.mkdir(parents=True, exist_ok=True)
    counts = {}
    with ThreadPoolExecutor(a.jobs) as pool:
        chosen = books(a)
        for (name, _), (state, d) in zip(chosen, pool.map(lambda b: compare(*b, a), chosen)):
            counts.setdefault(state, []).append(name)
            if state != "same":
                print(f"{state}\t{name}\t{sum(x[0] in '+-' for x in d[2:])}")
                print("\n".join(d[: a.show]), end="\n" if a.show else "")
    print(json.dumps({"format": a.format, "books": len(chosen), **{k: len(v) for k, v in counts.items()}}))
    return int(any(k in counts for k in ("different", "only 1.x")))


if __name__ == "__main__":
    sys.exit(main())
