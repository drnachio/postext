"""Verify the note regression without overwriting the original reader reports."""
import argparse
from pathlib import Path
import subprocess
import sys
import xml.etree.ElementTree as ET
import zipfile


def check(ok, *msg):
    if not ok:
        raise ValueError(msg)


def note_markup(folder):
    with zipfile.ZipFile(folder / "flow.epub") as z:
        files = [z.read(n) for n in z.namelist() if "/text/" in n and n.endswith(".xhtml")]
    root = [ET.fromstring(data) for data in files]
    bodies = [e for doc in root for e in doc.iter() if e.get("role") == "doc-footnote"]
    check(len(bodies) == 1, folder, len(bodies))
    return "".join(bodies[0].itertext()).split()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("read_host", type=Path)
    parser.add_argument("lantern_host", type=Path)
    parser.add_argument("before", type=Path, help="directory prefix ending before -read and -lantern")
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    base = Path(__file__).parent
    for name, host in [("read", args.read_host), ("lantern", args.lantern_host)]:
        before, after = (Path(f"{p}-{name}") for p in (args.before, args.after))
        names = ["book.html", "fixed.epub", "flow.html", "flow.epub"]
        changed = [f for f in names if (before / f).read_bytes() != (after / f).read_bytes()]
        check(changed == (["flow.html", "flow.epub"] if name == "read" else []), name, changed)
        if name == "read":
            first, final = map(note_markup, [before, after])
            check(first == ["1", *final] and final == "1 Its source is clear. ↩︎".split(), name, first, final)
            a, b = ((q / "flow.html").read_text() for q in (before, after))
            check(a.replace("<sup>1</sup>\u2002", "", 1) == b, "unexpected HTML change")
            with zipfile.ZipFile(before / "flow.epub") as a, zipfile.ZipFile(after / "flow.epub") as b:
                check(a.namelist() == b.namelist(), name, "package order")
                affected = [k for k in a.namelist() if a.read(k) != b.read(k)]
                check(len(affected) == 1 and "/text/" in affected[0], name, affected)
                k = affected[0]
                check(a.read(k).decode().replace("<sup>1</sup>\u2002", "", 1) == b.read(k).decode(),
                      "unexpected chapter change")
        compare = subprocess.run([sys.executable, "-B", str(base / "reader-diff.py"), str(host), str(after)],
                                 capture_output=True, check=False)
        # Both preserved reports include known disagreements. Require the exact diagnostics.
        original = (base / "results" / "reader" / f"{name}.diff.txt").read_bytes()
        check(compare.returncode == 1 and compare.stdout == original, name, compare.stderr, compare.stdout)
        print(name, "matches original differential report", "changed", changed)


if __name__ == "__main__":
    main()
