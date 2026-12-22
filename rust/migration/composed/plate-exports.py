"""Read the actual image, geometry and text emitted into six fixed editions."""
import argparse
from base64 import b64decode
from hashlib import sha256
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import fitz
from PIL import Image

PNG = Path("packages/postext-idml/corpus/pictures/lamp.png").read_bytes()
ALT = "Lámpara al amanecer"
UNIT = [1, 0, 0, 1, 0, 0]


def check(value, *info):
    if not value:
        raise ValueError(info)


def tags(element, name):
    return [el for el in element.iter() if el.tag.rsplit("}", 1)[-1] == name]


def one(element, name):
    result, = tags(element, name)
    return result


def near(a, b, eps=0.0001):
    return len(a) == len(b) and all(abs(x-y) < eps for x, y in zip(a, b))


def same(a, b, eps=0.0001):
    check(near(a, b, eps), a, b)


def numbers(value):
    return list(map(float, value.split()))


def point(transform, x, y):
    a, b, c, d, e, f = transform
    return a*x+c*y+e, b*x+d*y+f


def bounds(transform, rect):
    x, y, w, h = rect
    x0, y0 = point(transform, x, y)
    x1, y1 = point(transform, x+w, y+h)
    return min(x0, x1), min(y0, y1), max(x0, x1), max(y0, y1)


def destination(image):
    x, y, w, h = image["bounds"]
    l, t, cw, ch = image["crop"]
    return x-l*w/cw, y-t*h/ch, w/cw, h/ch


def read_svg(folder, page, image, transform):
    data = (folder/"art.svg").read_bytes()
    with ZipFile(folder/"fixed.epub") as z:
        check(z.read(f"OEBPS/art/page-{page+1}.svg") == data, folder, "EPUB artwork")
    root = ET.fromstring(data)
    picture = one(root, "image")
    parents = {child: el for el in root.iter() for child in el}
    group = parents[picture]
    clip = group.get("clip-path")[5:-1]
    clipped, = [c for c in tags(root, "clipPath") if c.get("id") == clip]
    def rect(item):
        return [float(item.get(k)) for k in ("x", "y", "width", "height")]
    same(rect(one(clipped, "rect")), image["bounds"])
    same(rect(picture), destination(image))
    tr = parents[group].get("transform", "matrix(1 0 0 1 0 0)")
    same(numbers(tr[7:-1]), transform)
    check(picture.get("aria-label") == ALT, "SVG alt")
    src = picture.get("{http://www.w3.org/1999/xlink}href")
    check(b64decode(src.split(",", 1)[1]) == PNG, "SVG data")


def word_box(anchor):
    x, y = [int(n.text)/12700 for n in tags(anchor, "posOffset")]
    w, h = [int(one(anchor, "extent").get(k))/12700 for k in ("cx", "cy")]
    r = int(one(anchor, "xfrm").get("rot", "0")) / 60000
    return x+w/2, y+h/2, w, h, r


def expected_box(transform, rect):
    x, y, w, h = rect
    angle = transform[1]*90
    return *point(transform, x+w/2, y+h/2), w, h, angle


def read_word(folder, image, transform, prefix):
    with ZipFile(folder/(prefix+"fixed.docx")) as z:
        media = [z.read(q) for q in z.namelist() if q.startswith("word/media/")]
        check(media == [PNG], "Word media")
        xml = ET.fromstring(z.read("word/document.xml"))
    anchors = tags(xml, "anchor")
    picture, = [a for a in anchors if tags(a, "blip")]
    check(one(picture, "docPr").get("descr") == ALT, "Word alt")
    same(word_box(picture), expected_box(transform, image["bounds"]))
    rect = one(picture, "srcRect")
    crop = [int(rect.get(k, 0))/100000 for k in ("l", "t", "r", "b")]
    x, y, w, h = image["crop"]
    same(crop, (x, y, 1-x-w, 1-y-h), 0.000006)
    return anchors, picture


def read_idml(folder, sheet, image, transform, prefix):
    with ZipFile(folder/(prefix+"book.idml")) as z:
        files = [ET.fromstring(z.read(q)) for q in z.namelist() if q.startswith("Spreads/")]
    spread, = [e for e in files if tags(e, "Image")]
    frame, = [a for a in tags(spread, "Rectangle") if tags(a, "Image")]
    pic = one(frame, "Image")
    check(frame.get("Name") == ALT, "IDML picture name")
    check(b64decode(one(pic, "Contents").text) == PNG, "IDML data")
    page = one(spread, "Page")
    page_x, page_y = numbers(page.get("ItemTransform"))[-2:]
    offset = sheet["trim"][0]-page_x, sheet["trim"][1]-page_y
    a, b, c, d, e, f = numbers(frame.get("ItemTransform"))
    same([a, b, c, d], transform[:4])
    x, y, w, h = image["bounds"]
    same([e+offset[0], f+offset[1]], point(transform, x+w/2, y+h/2))
    corners = [numbers(t.get("Anchor")) for t in tags(frame, "PathPointType")]
    for pair, (u, v) in zip(corners, [(-1, -1), (-1, 1), (1, 1), (1, -1)], strict=True):
        same(pair, [u*w/2, v*h/2])
    dx, dy, dw, dh = destination(image)
    same(numbers(pic.get("ItemTransform")), [dw/200, 0, 0, dh/240, dx-x-w/2, dy-y-h/2])
    return spread, frame, offset


def description_only(before, current, frame):
    """The only added bytes must be the custom description of this image."""
    option, = frame.findall("ObjectExportOption")
    check(option.attrib == {"AltTextSourceType": "SourceCustom", "CustomAltText": ALT}, current)
    expected = f'<ObjectExportOption AltTextSourceType="SourceCustom" CustomAltText="{ALT}"/>'.encode()
    differences = []
    with ZipFile(before) as a, ZipFile(current) as b:
        check(a.namelist() == b.namelist(), current, "file order")
        for path in a.namelist():
            left, right = a.read(path), b.read(path)
            if left == right:
                continue
            check(path.startswith("Spreads/") and right.count(expected) == 1, current, path)
            check(left == right.replace(expected, b"", 1), current, "other XML changes")
            differences.append(path)
    check(len(differences) == 1, current, differences)


def read_pdf(path, page, sheet, image, transform):
    with fitz.open(path) as doc:
        p = doc[page]
        for box, key in [(p.rect, "bounds"), (p.trimbox, "trim"), (p.bleedbox, "bleed")]:
            same(box, bounds(UNIT, sheet[key]))
        check(p.read_contents().count(b" CS 1 SCN") == 8, "registration marks")
        picture, = p.get_image_info()
        check((picture["width"], picture["height"]) == (200, 240), "PDF intrinsic")
        dx, dy, dw, dh = destination(image)
        a, b, c, d = transform[:4]
        matrix = (a*dw, b*dw, c*dh, d*dh, *point(transform, dx, dy))
        same(picture["transform"], matrix)
        viewport = bounds(transform, image["bounds"])
        clips = [v["scissor"] for v in p.get_drawings(extended=True) if v["type"] == "clip"]
        check(any(near(r, viewport) for r in clips), "PDF crop", clips, viewport)
        alternatives = [doc.xref_get_key(i, "Alt")[1] for i in range(1, doc.xref_length())
                        if doc.xref_get_key(i, "S")[1] == "/Figure"]
        check(alternatives == [ALT], "PDF figure", alternatives)
        text = p.get_text()
        check("Luz." in text and "Museo." in text, "PDF caption and note", text)
        return [round(x, 6) for x in matrix]


def read_pixels(folder, page, image, transform, band):
    """Check flat areas away from anti-aliased edges, letters and the band."""
    dx, dy, dw, dh = destination(image)
    left, top, width, height = image["bounds"]
    points = []
    with Image.open("packages/postext-idml/corpus/pictures/lamp.png") as original:
        for i in range(1, 21):
            for j in range(1, 25):
                x, y = left+width*i/21, top+height*j/25
                px, py = point(transform, x, y)
                if band:
                    bx, by, bw, bh = band["bounds"]
                    if bx-1 <= px < bx+bw+1 and by-1 <= py < by+bh+1:
                        continue
                sx, sy = int(200*(x-dx)/dw), int(240*(y-dy)/dh)
                colors = original.crop((sx-5, sy-5, sx+6, sy+6)).getcolors(1)
                if colors:
                    points.append((px, py, colors[0][1]))
    check(len(points) > 80 and len({c for _, _, c in points}) >= 2, folder, len(points))
    with fitz.open(folder/"print.pdf") as doc:
        for dpi in [72, 144, 288]:
            pixels = doc[page].get_pixmap(dpi=dpi)
            with Image.open(folder/f"{dpi}.png") as bitmap:
                for px, py, expected in points:
                    x, y = int(px*dpi/72), int(py*dpi/72)
                    cpu, printed = bitmap.getpixel((x, y))[:3], pixels.pixel(x, y)
                    check(cpu == expected and printed == expected, folder.name, dpi, x, y, cpu, printed, expected)
    return len(points)


def name(anchor):
    return one(anchor, "docPr").get("name").split()[1]


def idml_box(element, offset):
    a, b, c, d, x, y = numbers(element.get("ItemTransform"))
    same([a, b, c, d], [1, 0, 0, 1])
    points = [numbers(t.get("Anchor")) for t in tags(element, "PathPointType")]
    check(len(points) == 4, "IDML frame corners", len(points))
    x0, y0 = points[0]
    x1, y1 = points[2]
    return x+x0+offset[0], y+y0+offset[1], x1-x0, y1-y0


def check_text(lines, anchors, spread, offset):
    frames = tags(spread, "TextFrame")
    text = [a for a in anchors if name(a) in ("caption", "note")]
    for line, anchor, frame in zip(lines, text, frames, strict=True):
        expected = "note" if line["role"] == "resourceNote" else "caption"
        check(name(anchor) == expected, expected)
        x, y, w, h = line["bounds"]
        ax, ay, aw, ah, angle = word_box(anchor)
        # Word adds two points of line slack on each side.
        same((ax-aw/2+2, ay-ah/2, aw-4, angle), (x, y, w, 0))
        left, top, width, height = idml_box(frame, offset)
        first = float(one(frame, "TextFramePreference").get("MinimumFirstBaselineOffset"))
        same((left, top, top+first), (x, y, line["baseline"]))
        check(width >= w-0.0001 and height >= h-0.0001, width, height, line)
    return text, frames


def check_background(folder, prefix, sheet, fragment, picture, anchors, spread, frame, offset):
    band = sheet["design"]["plate"]["band"]
    text, frames = check_text(fragment["lines"], anchors, spread, offset)
    word = [a for a in anchors if name(a) == "box"]
    rectangles = [a for a in tags(spread, "Rectangle") if a is not frame]
    check(len(word) <= int(bool(band)) and len(rectangles) <= int(bool(band)), "extra backgrounds")
    if word:
        box, = word
        same(word_box(box), expected_box(UNIT, band["bounds"]))
        color = one(one(box, "solidFill"), "srgbClr").get("val")
        check(color == bytes(band["color"][:3]).hex().upper(), "Word colour", color)
        # First compare the two Word planes, then relative height.
        def z(el):
            return 1-int(el.get("behindDoc")), int(el.get("relativeHeight"))
        check(z(picture) < z(box) and all(z(box) < z(t) for t in text), "Word z order")
        check(not tags(box, "t") and not one(box, "docPr").get("descr"), "Word text duplicate")
    if rectangles:
        box, = rectangles
        same(idml_box(box, offset), band["bounds"])
        fill = box.get("FillColor")
        if fill == "Color/Paper":
            check(band["color"] == [255]*4, "IDML paper")
        else:
            with ZipFile(folder/(prefix+"book.idml")) as z:
                graphic = ET.fromstring(z.read("Resources/Graphic.xml"))
            c, = [v for v in tags(graphic, "Color") if v.get("Self") == fill]
            check(c.get("Space") == "RGB", fill, c.attrib)
            same(numbers(c.get("ColorValue")), band["color"][:3])
        order = list(spread.iter())
        check(order.index(frame) < order.index(box) and all(order.index(box) < order.index(t)
                                                           for t in frames), "IDML order")
        check(not tags(box, "Image") and box.get("StrokeWeight") == "0", "extra art")
    return dict(word=bool(word) == bool(band), idml=bool(rectangles) == bool(band),
                expected=band, lines=len(text), idmlExportOptions=bool(tags(frame, "ObjectExportOption")))


def timing(path):
    out = {}
    for key, formats in json.loads(path.read_text()).items():
        out[key] = {}
        for fmt, samples in formats.items():
            check(len(samples) == 101 and samples == sorted(samples), key, fmt)
            out[key][fmt] = [samples[i] for i in [50, 95, 99]]
    check(set(out) == {"bleed", "trim-color", "trim-plain"}, path)
    return out


def main(args):
    a, b = args.root/"wasm", args.root/"node"
    assets = sorted(p.relative_to(a) for p in a.glob("*/*"))
    check(assets == sorted(p.relative_to(b) for p in b.glob("*/*")), "copy inventory")
    for path in assets:
        check((a/path).read_bytes() == (b/path).read_bytes(), path, "bindings")
    if args.pre_alternatives:
        check(args.before or not args.bands, "supply the earlier band report")
        old = args.pre_alternatives/"wasm"
        check(assets == sorted(p.relative_to(old) for p in old.glob("*/*")), "baseline inventory")
        for path in assets:
            if path.suffix != ".idml":
                check((old/path).read_bytes() == (a/path).read_bytes(), path, "unrelated change")
    rows = {}
    cases = ["content", "trim", "bleed"]
    cases += (["content-color", "trim-color", "bleed-color", "trim-plain", "trim-above", "bleed-note"]
              if args.bands else ["cw", "ccw", "upright"])
    check(set(cases) == {s.name for s in a.iterdir()}, "matrix")
    check(len(assets) == len(cases)*(6 if args.bands else 11), "files")
    for key in cases:
        folder = a/key
        entries = {}
        for prefix in (["", "edited-"] if args.bands else [""]):
            control = folder/(prefix+"sheet.json")
            rec = json.loads(control.read_text())
            sheet, page, index = rec["sheet"], rec["page"], rec["index"]
            fragment = sheet["fragments"][index]
            image, transform = fragment["object"], fragment["transform"]
            check(image["alt"] == ALT, "alternative")
            anchors, picture = read_word(folder, image, transform, prefix)
            spread, frame, offset = read_idml(folder, sheet, image, transform, prefix)
            row = dict(sheet=sha256(control.read_bytes()).hexdigest())
            entries["edit" if prefix else "initial"] = row
            if args.pre_alternatives:
                filename = prefix+"book.idml"
                original = args.pre_alternatives/"wasm"/key/filename
                description_only(original, folder/filename, frame)
                row["originalIdml"] = sha256(original.read_bytes()).hexdigest()
                row["customAltText"] = ALT
            if args.bands:
                row.update(check_background(folder, prefix, sheet, fragment, picture, anchors,
                                            spread, frame, offset))
                row["files"] = {name: sha256((folder/(prefix+name)).read_bytes()).hexdigest()
                                for name in ("fixed.docx", "book.idml")}
            else:
                read_svg(folder, page, image, transform)
                for file in ("ua1.pdf", "ua2.pdf", "print.pdf"):
                    row[file] = read_pdf(folder/file, page, sheet, image, transform)
                row["samples"] = read_pixels(folder, page, image, transform,
                                             (sheet["design"].get("plate") or {}).get("band"))
        rows[key] = entries
    result = dict(rows=rows, copies=len(assets))
    states = [item for entries in rows.values() for item in entries.values()]
    if args.bands:
        result["timing"] = {h: timing(args.root/(h+".json")) for h in ("node", "wasm")}
        result["matches"] = {k: sum(q[k] for q in states) for k in ("word", "idml")}
        print(len(states), "states", result["matches"], sum(bool(q["expected"]) for q in states), "bands")
        if args.require:
            check(all(q["word"] and q["idml"] for q in states), "missing bands")
        if args.before:
            before = json.loads(args.before.read_text())["rows"]
            for key, entries in rows.items():
                for state, item in entries.items():
                    old = before[key][state]
                    for prop in ("sheet", "expected", "lines"):
                        check(old[prop] == item[prop], key, state, prop)
                    if args.pre_alternatives:
                        check(old["files"]["book.idml"] == item["originalIdml"], key, state, "IDML baseline")
                        check(old["files"]["fixed.docx"] == item["files"]["fixed.docx"], key, state, "Word baseline")
                    elif old["expected"] is None:
                        check(old["files"] == item["files"], key, state, "unchanged controls")
    else:
        print(len(states), "pages", sum(q["samples"] for q in states), "points at three densities")
    if args.output:
        with args.output.open("x") as f:
            print(json.dumps(result, indent=2, ensure_ascii=False), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("--bands", action="store_true")
    p.add_argument("--require", action="store_true")
    p.add_argument("--before", type=Path)
    p.add_argument("--pre-alternatives", type=Path, help="frozen edition directory before #2592")
    p.add_argument("--output", type=Path)
    main(p.parse_args())
