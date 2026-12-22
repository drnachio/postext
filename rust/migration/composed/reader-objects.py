"""Record the retained keys and answers controls to stdout."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import zipfile


def checks(path):
    if path.suffix == ".epub":
        with zipfile.ZipFile(path) as z:
            names = [name for name in z.namelist() if name.endswith((".xhtml", ".svg", ".ncx", ".opf"))]
            text = "\n".join(z.read(name).decode() for name in names)
    elif path.suffix in (".html", ".svg"):
        text = path.read_text()
    else:
        text = ""
    data = path.read_bytes()
    item = dict(bytes=len(data), sha256=sha256(data).hexdigest())
    if text:
        item.update(swatchMarkers=text.count("\u2064"), labelMarkers=text.count("\ue1a0"),
                    swatches=text.count('class="pt-swatch"'), chips=text.count('class="pt-chip '))
    return item


def report(path):
    return json.loads(Path(str(path) + ".json").read_bytes())


def metrics(rows):
    return [{k: round(v, 6) if k in ("p50", "p95", "p99") else v for k, v in row.items()} for row in rows]


if __name__ == "__main__":
    wasm, addon, rust, sessions = map(Path, sys.argv[1:])
    a, b, c, d = map(report, [wasm, addon, rust, sessions])
    if a["objects"] != b["objects"] or a["pages"] != b["pages"]:
        raise ValueError("1.x VDT controls disagree")
    for name in ("flow.epub", "fixed.epub", "book.html"):
        if (wasm / name).read_bytes() != (addon / name).read_bytes():
            raise ValueError("1.x publication differs", name)
    for ext in ("html", "epub"):
        if (rust / ("ua1-flow." + ext)).read_bytes() != (sessions / ("source." + ext)).read_bytes():
            raise ValueError("session publication differs", ext)
    if (sessions / "source.fixed.html").exists():
        for ext, filename in [("fixed.html", "ua1-book.html"), ("fixed.epub", "ua1-fixed.epub"),
                              ("svg", "page.svg"), ("pdf", "ua1-book.pdf")]:
            if (rust / filename).read_bytes() != (sessions / ("source." + ext)).read_bytes():
                raise ValueError("fixed session publication differs", ext)
    if {r["n"] for r in (a, b, c, d)} != {101} or {r["warmup"] for r in (a, b, c, d)} != {5}:
        raise ValueError("sample size")
    print(json.dumps(dict(node=a["node"], legacyVersion=a["version"], n=101, warmup=5, unit="ms",
                          legacyPages=a["pages"], pages=c["results"][0]["pages"],
                          legacyWasm=metrics(a["data"]), legacyNode=metrics(b["data"]),
                          native=metrics(c["results"][0]["data"]),
                          sessions={k: metrics(v) for k, v in d["hosts"].items()},
                          legacyFiles={n: checks(wasm / n) for n in ["book.html", "flow.epub", "fixed.epub"]},
                          files={p.name: checks(p) for p in sorted(rust.iterdir()) if p.is_file()}), indent=2))
