"""Check actual word margins and code links in two small publications."""
from argparse import ArgumentParser
from collections import Counter
import hashlib
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import zipfile

import pymupdf as pdf

ROOT = Path(__file__).parent
ORIGINAL = json.loads((ROOT / "baseline/word-publication-hosts.json").read_text())
URL = "https://example.org/"
COMMAND = "postext build --watch and render twice"
TEXT = {
    "word-ends": ["echo red　blue　ink now.", "echo 300　000　000 now."] * 2,
    "code-labels": [
        "Write echo here.", "Try echo now.", "See (echo), foo. Call café.",
        "Split postext build --watch across a line with echo file path inside.",
        "Use x::y or a/b/c in a link.", "xechoy and echo/file.",
        f"Use {COMMAND} to read more.",
    ],
}
TEXT["word-ends"].insert(3, TEXT["word-ends"][0])


def check(ok, *message):
    if not ok:
        raise ValueError(message)


def digest(path):
    return {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(path.iterdir())}


def compact(text):
    return re.sub(r"[ \t\r\n]", "", text)


def verify_text(sample, content, wide=True):
    expected = compact("".join(TEXT[sample]))
    found = compact(content)
    if not wide:
        expected = expected.replace("　", "")
    check(found == expected, sample, expected, found)


class Reading(HTMLParser):
    def __init__(self):
        super().__init__()
        self.words = []
        self.labels = []
        self.active = None
        self.code = 0

    def handle_starttag(self, name, attrs):
        if name == "code":
            self.code += 1
        if name == "a":
            check(self.active is None, "nested link")
            self.active = (dict(attrs).get("href"), [])

    def handle_data(self, text):
        self.words.append(text)
        if self.active is not None:
            self.active[1].append(text)

    def handle_endtag(self, name):
        if name == "a":
            url, text = self.active
            self.labels.append((url, "".join(text)))
            self.active = None


def anchors(sample, markup):
    markup = re.sub(r"<(svg|style|script|nav)\b[^>]*>.*?</\1>", "", markup, flags=re.S)
    section = "main" if "<main" in markup else "body"
    reader = Reading()
    reader.feed(re.search(fr"<{section}\b[^>]*>(.*?)</{section}>", markup, flags=re.S)[1])
    reader.close()
    check(reader.active is None, sample, "unclosed link")
    verify_text(sample, "".join(reader.words))
    return {"links": reader.labels, "codeElements": reader.code}


def books(path, sample):
    data = {}
    for suffix in ("book", "flow"):
        page = path / f"ua1-{suffix}.html"
        if page.exists():
            data[page.name] = anchors(sample, page.read_text())
    for layout in ("flow", "fixed"):
        name = f"ua1-{layout}.epub"
        with zipfile.ZipFile(path / name) as book:
            files = [member for member in book.namelist()
                     if member.endswith(".xhtml") and not member.endswith("nav.xhtml")]
            check(len(files) == 1, path, files)
            data[name] = anchors(sample, book.read(files[0]).decode())
    return data


def objects(doc):
    for i in range(1, doc.xref_length()):
        try:
            yield i, doc.xref_object(i)
        except RuntimeError as err:
            if "cannot find object in xref" not in str(err):
                raise


def links(page):
    doc = page.parent
    nodes = [(i, o) for i, o in objects(doc) if "/Type /StructElem" in o and "/S /Link" in o]
    found = []
    for a in page.get_links():
        i = a["xref"]
        check(doc.xref_get_key(i, "StructParent")[0] == "int", "unowned annotation", i)
        owner = [(k, o) for k, o in nodes if f"/Obj {i} 0 R" in o]
        check(len(owner) == 1 and "/MCID " in owner[0][1], "invalid link node", owner)
        area = [round(x, 4) for x in a["from"]]
        check(area[2] > area[0] and area[3] > area[1], "empty annotation", a)
        found.append([a["uri"], doc.xref_get_key(i, "Contents")[1], area, owner[0][0]])
    check(set(n for *_, n in found) == {n for n, _ in nodes}, "orphan link structure")
    return found


def trace(page, sample):
    chars = []
    spaces = []
    for run in page.get_texttrace():
        rgb = tuple(round(v * 255) for v in run["color"])
        face = re.sub(r"-[0-9]+$", "", run["font"])
        prior = None
        for c, gid, (x, y), box in run["chars"]:
            # MuPDF reports the extra scalar of an fi ligature at the
            # original position with no further advance.
            tail = gid == -1 and prior == ("f", x, y) and c == ord("i") and box[0] == box[2]
            check(gid > 0 or tail, sample, "unmapped glyph", chr(c))
            prior = (chr(c), x, y)
            ch = chr(c)
            if ch.isspace():
                spaces.append(ch)
            if sample == "code-labels" or not ch.isspace():
                chars.append((ch, face, rgb, tail, run["size"], x, y))
    return chars, Counter(spaces)


def compare_ink(a, b):
    check(len(a) == len(b), len(a), len(b))
    delta = [0., 0.]
    for x, y in zip(a, b):
        check(x[:4] == y[:4] and abs(x[4] - y[4]) < 0.0001, x, y)
        delta = [max(d, abs(p - q)) for d, p, q in zip(delta, x[5:], y[5:])]
    return {"characters": len(a), "ligatureTails": sum(t[3] for t in a), "maxDeltaPt": delta}


def paintings(page):
    paths = page.get_drawings()
    frames = [d for d in paths if d["color"] is not None and d["width"] > 0]
    fills = [d for d in paths if d["fill"] is not None and d["fill"] != (1., 1., 1.)]
    check(len(frames) == len(fills), len(frames), len(fills))
    return [[*f["rect"], *s["rect"], s["width"], *f["fill"], *s["color"]] for f, s in zip(fills, frames)]


def raster(lhs, rhs):
    result = {}
    for dpi in (72, 144, 288):
        a, b = [p.get_pixmap(dpi=dpi).samples for p in (lhs, rhs)]
        check(len(a) == len(b), dpi)
        result[dpi] = {"channels": sum(x != y for x, y in zip(a, b)),
                       "max": max(abs(x - y) for x, y in zip(a, b))}
    return result


def compare_pdf(sample, host, native):
    a, b = [pdf.open(p) for p in (host, native)]
    check(len(a) == len(b) == 1, sample)
    check(a[0].rect == b[0].rect, sample)
    x, y = a[0], b[0]
    ht, hs = trace(x, sample)
    nt, ns = trace(y, sample)
    verify_text(sample, x.get_text(), "　" in x.get_text())
    verify_text(sample, y.get_text())
    if sample == "word-ends":
        check(ns["　"] == 10 and y.get_text().count("　") == 10, sample, ns)
    h, n = paintings(x), paintings(y)
    check(len(h) == len(n) == (14 if sample == "code-labels" else 0), h, n)
    result = {"hostLinks": links(x), "rustLinks": links(y),
              "hostSpaces": hs, "rustSpaces": ns, "frames": len(h),
              "ink": compare_ink(ht, nt), "raster": raster(x, y)}
    if h:
        result["frameDelta"] = [max(abs(u - v) for u, v in zip(l, r)) for l, r in zip(zip(*h), zip(*n))]
    return result


def check_labels(pairs, sample, full, split):
    labels = {}
    counts = Counter()
    for href, label, *_ in pairs:
        labels[href] = labels.get(href, "") + compact(label)
        counts[href] += 1
    expected = {}
    if sample == "code-labels":
        expected[URL + "help"] = "readmore"
        if full:
            expected.update({URL: "echo", URL + "build": compact(COMMAND)})
    if URL + "help" in labels:
        # Fixed-layout words can include glued closing punctuation.
        labels[URL + "help"] = labels[URL + "help"].removesuffix(".")
    check(labels == expected, sample, labels, expected)
    if full and sample == "code-labels":
        check(counts == Counter({URL: 1, URL + "build": 2 if split else 1, URL + "help": 1}), counts)


def timing(path):
    side = path.with_suffix(".json")
    if not side.is_file():
        return None
    data = json.loads(side.read_text())
    check(data["n"] in (0, 101), side)
    for row in data["results"]:
        check(row["pages"] == 1, side)
        for file in row["data"]:
            actual = path / (row["profile"] + "-" + file["name"])
            check(file["bytes"] == actual.stat().st_size, actual)
            if data["n"]:
                check(0 < file["p50"] <= file["p95"] <= file["p99"], file)
    return data


def same_text_before_links(a, b):
    # This fixture has no authored anchors other than the three links.
    markup = re.compile(rb"</?a(?: [^>]*)?>")
    check(markup.sub(b"", a) == markup.sub(b"", b), "non-link change in reader")


def same_art(sample, before, after):
    result = {"pdf": {}, "reader": []}
    check(sorted(p.name for p in before.iterdir()) == sorted(p.name for p in after.iterdir()), before)
    for old in sorted(before.iterdir()):
        new = after / old.name
        if old.suffix == ".pdf":
            x, y = [pdf.open(p)[0] for p in (old, new)]
            check_labels(links(x), sample, False, True)
            check(x.rect == y.rect and x.get_text() == y.get_text(), old)
            check(trace(x, sample) == trace(y, sample) and paintings(x) == paintings(y), old)
            pixels = result["pdf"][old.name] = raster(x, y)
            check(all(r["channels"] == 0 for r in pixels.values()), old)
        elif old.suffix == ".epub":
            with zipfile.ZipFile(old) as a, zipfile.ZipFile(new) as b:
                check(a.namelist() == b.namelist(), old)
                for k in a.namelist():
                    if k.endswith(".xhtml") and not k.endswith("nav.xhtml"):
                        same_text_before_links(a.read(k), b.read(k))
                        result["reader"].append(f"{old.name}/{k}")
                    else:
                        check(a.read(k) == b.read(k), old, k)
        elif old.suffix == ".html":
            same_text_before_links(old.read_bytes(), new.read_bytes())
            result["reader"].append(old.name)
        else:
            check(old.read_bytes() == new.read_bytes(), old)
    for record in books(before, sample).values():
        check_labels(record["links"], sample, False, False)
    return result


def linked_artifacts(args, data):
    sample = args.sample
    check(sample == "code-labels" and args.previous_host and args.previous_rust,
          "provide both original 1.x directories and the original Rust directory")
    pins = json.loads((ROOT / "baseline/publication-code-labels.json").read_text())
    wasm, addon = args.previous_host
    check(digest(wasm) == digest(addon) == pins["host"] == ORIGINAL[sample], "wrong original hosts")
    check(digest(args.previous_rust) == pins["rust"], "wrong original Rust publication")
    data["previous"] = {"host": same_art(sample, wasm, args.wasm),
                        "rust": same_art(sample, args.previous_rust, args.rust)}


def linked_rects(item):
    a, b = item["hostLinks"], item["rustLinks"]
    check([x[:3] for x in a] == [x[:3] for x in b], a, b)
    # A wrapped PDF link may use a single Link with two OBJRs or one
    # Link per row. Each annotation must belong to its own destination.
    for links_ in (a, b):
        check([v[1] for v in links_] == ["echo", "postext build --watch and", "render twice", "read more."], links_)
        owners = {}
        for url, _, _, owner in links_:
            check(owners.setdefault(owner, url) == url, links_)


def frame_evidence(args, data):
    from code_contours import independent_reader, integral_trial, paths

    check(args.sample == "code-labels" and args.require_links, "use code-labels with --require-links")
    previous = json.loads((ROOT / "results/publication-code-labels.json").read_text())
    check(digest(args.frames_before) == previous["rust"], "wrong original frames")
    check(books(args.frames_before, args.sample) == data["rustBooks"], "changed links")
    for name in ("ua1-flow.html", "ua1-flow.epub"):
        check(data["rust"][name] == previous["rust"][name], name)
    for profile, item in data["pdf"].items():
        name = f"{profile}-book.pdf"
        host, native = args.wasm / name, args.rust / name
        a, b, old = [pdf.open(p)[0] for p in (host, native, args.frames_before / name)]
        check(links(old) == links(b) and old.get_text() == b.get_text(), name)
        check(trace(old, args.sample) == trace(b, args.sample), name, "changed glyph origins")
        left, right, prior = map(paths, [a, b, old])
        check(prior[1::2] == right[1::2], "changed border")
        check(all(l != r for l, r in zip(prior[::2], right[::2])), "unchanged inset")
        points = [abs(l - r) for a1, b1 in zip(left, right) for l, r in zip(a1, b1)]
        check(max(points) < 0.000025 and max(item["frameDelta"]) < 0.000025, max(points))
        item["paths"] = {"coordinates": len(points), "maxDeltaPt": max(points)}
        item["poppler"] = independent_reader(host, native)
        trial = integral_trial(host)
        check(links(trial) == links(a) and trial.get_text() == a.get_text(), name)
        ink = compare_ink(trace(trial, args.sample)[0], trace(b, args.sample)[0])
        check(ink["maxDeltaPt"][0] < 0.000025, ink)
        item["inMemoryWidthTrial"] = {"ink": ink, "raster": raster(trial, b)}
        print("Frame coordinates", item["paths"], "Poppler", item["poppler"]["maxDeltaPt"])
    check(digest(args.wasm) == data["host"], "modified input")


def main():
    parser = ArgumentParser()
    parser.add_argument("sample", choices=TEXT)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("addon", type=Path)
    parser.add_argument("rust", type=Path)
    parser.add_argument("--native-links", action="store_true")
    parser.add_argument("--require-links", action="store_true")
    parser.add_argument("--previous-host", type=Path, nargs=2, metavar=("WASM", "ADDON"))
    parser.add_argument("--previous-rust", type=Path)
    parser.add_argument("--frames-before", type=Path)
    parser.add_argument("--require-pixels", action="store_true")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    sample = args.sample
    host = digest(args.wasm)
    check(host == digest(args.addon), "different host artifacts")
    previous = args.previous_host or args.previous_rust
    linked = args.require_links or bool(previous)
    if not previous:
        pin = ORIGINAL[sample]
        if linked:
            check(sample == "code-labels", sample)
            pin = json.loads((ROOT / "results/publication-code-labels.json").read_text())["host"]
        check(host == pin, "changed host artifact", host)
    data = {"host": host, "rust": digest(args.rust), "pdf": {},
            "timings": {name: timing(getattr(args, name)) for name in ("wasm", "addon", "rust")}}
    data["hostBooks"] = books(args.wasm, sample)
    data["rustBooks"] = books(args.rust, sample)
    if previous:
        linked_artifacts(args, data)
    for key in ("hostBooks", "rustBooks"):
        full = linked or (key == "rustBooks" and args.native_links)
        for file, record in data[key].items():
            check_labels(record["links"], sample, full, "flow" not in file)
    for profile in ("ua1", "ua2"):
        name = f"{profile}-book.pdf"
        item = data["pdf"][profile] = compare_pdf(sample, args.wasm / name, args.rust / name)
        check_labels(item["hostLinks"], sample, linked, True)
        check_labels(item["rustLinks"], sample, linked or args.native_links, True)
        if linked:
            linked_rects(item)
        print(sample, profile, item["ink"], "annotations", len(item["hostLinks"]), len(item["rustLinks"]))
        print("Different RGB channels by resolution", item["raster"])
        if args.require_pixels or sample == "word-ends":
            check(all(r["channels"] == 0 for r in item["raster"].values()), name, "different pixels")
    if args.frames_before:
        frame_evidence(args, data)
    if args.report:
        with args.report.open("x") as f:
            print(json.dumps(data, ensure_ascii=False, indent=2), file=f)


if __name__ == "__main__":
    main()
