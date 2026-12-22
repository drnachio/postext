"""Audit editable poster frames and physical controls against 1.x drawing commands."""
from base64 import b64decode
from math import cos, radians, sin
from xml.etree import ElementTree as ET

from anchor_checks import check


def numbers(s):
    return [float(v) for v in s.split()]


def close(a, b):
    # IDML writes four places. Each value may differ by half of one unit.
    return len(a) == len(b) and all(abs(x-y) <= 0.000050001 for x, y in zip(a, b))


def geometry(item, commands, offset):
    """Compare every incoming handle, anchor and outgoing handle."""
    check(item.get("ItemTransform") == "1 0 0 1 0 0", "world polygon")
    for section, path in zip(item.iter("GeometryPathType"), commands, strict=True):
        check(section.get("PathOpen") == "false" and path[-1]["op"] == "Z", "closed contour")
        points = []
        for cmd in path[:-1]:
            def pair(suffix):
                return [cmd["x"+suffix]+offset[0], cmd["y"+suffix]+offset[1]]
            p = pair("")
            if cmd["op"] == "C":
                points[-1][2] = pair("1")
                points.append([p, pair("2"), p])
            else:
                check(cmd["op"] in ("M", "L"), cmd)
                points.append([p, p, p])
        if close(points[-1][0], points[0][0]):
            points[0][1] = points.pop()[1]
        for actual, expected in zip(section.iter("PathPointType"), points, strict=True):
            for field, p in zip(("Anchor", "LeftDirection", "RightDirection"), expected, strict=True):
                check(close(numbers(actual.attrib[field]), p), (field, actual.attrib, p))


def rectangle(item, ref, offset, rotation):
    r = ref["rect"]
    x, y = r["width"]/2, r["height"]/2
    a = radians(rotation)
    matrix = [cos(a), sin(a), -sin(a), cos(a), offset[0]+r["x"]+x, offset[1]+r["y"]+y]
    check(close(numbers(item.attrib["ItemTransform"]), matrix), (item.attrib, matrix))
    for node, p in zip(item.iter("PathPointType"), [(-x, -y), (-x, y), (x, y), (x, -y)], strict=True):
        for k in ("Anchor", "LeftDirection", "RightDirection"):
            check(close(numbers(node.attrib[k]), p), (node.attrib, p))
    for corner in ("TopLeft", "TopRight", "BottomLeft", "BottomRight"):
        if ref.get("radius"):
            check(item.get(corner+"CornerOption") == "RoundedCorner", item.attrib)
        check(close([float(item.get(corner+"CornerRadius", 0))], [ref.get("radius", 0)]), item.attrib)


def channels(color):
    data = bytes.fromhex(color[1:])
    return [*data[:3]], data[3] if len(data) == 4 else 255


def check_paint(swatches, item, fill, stroke):
    alpha = 255
    for field, color in [("StrokeColor", stroke and stroke["color"]), ("FillColor", fill)]:
        label = item.get(field)
        if not color:
            check(label == "Swatch/None", item.attrib)
            continue
        rgb, alpha = channels(color)
        check(swatches[label] == rgb, (label, rgb))
    data = item.find("TransparencySetting/BlendingSetting")
    check(close([float(data.get("Opacity")) if data is not None else 100], [100*alpha/255]), (item.attrib, alpha))
    check(close([float(item.get("StrokeWeight"))], [stroke["widthPx"] if stroke else 0]), item.attrib)
    if stroke:
        check(item.get("EndJoin") == "RoundEndJoin", item.attrib)


def inspect(parts, w, lamp, *, original=False):
    key, video = w["key"], w["video"]
    root = ET.fromstring(parts["designmap.xml"])
    sheet, = [ET.fromstring(data) for name, data in parts.items()
              if name.startswith("Spreads/") and b"<Image " in data]
    page, = sheet.iter("Page")
    offset = numbers(page.attrib["ItemTransform"])[-2:]
    frame, *art = [s for s in sheet.iter() if s.tag in ("Rectangle", "Polygon")]
    check(frame.get("ContentType") == "GraphicType" and frame.get("Name") == "Velero", key)
    option, = sheet.iter("ObjectExportOption")
    check(option in list(frame) and option.attrib["CustomAltText"] == "Velero", (key, "alternative"))
    image, = sheet.iter("Image")
    check(image in list(frame) and b64decode(image.findtext("Properties/Contents")) == lamp, (key, "poster"))
    link = image.find("Link")
    check(link.get("LinkResourceURI") == "file:Links/lamp.png" and link.get("StoredState") == "Embedded", key)
    ref = w["items"][0]
    turn = ref.get("rotate", 0)
    rectangle(frame, ref, offset, turn)
    width, height = (ref["rect"][k] for k in ("width", "height"))
    check(close(numbers(image.attrib["ItemTransform"]), [width/200, 0, 0, height/240, -width/2, -height/2]), key)
    active = not original and video.get("linkPoster") and video.get("link")
    sources = list(root.iter("HyperlinkPageItemSource"))
    links = list(root.iter("Hyperlink"))
    destinations = list(root.iter("HyperlinkURLDestination"))
    if active:
        src, = sources
        target, = destinations
        ref_link, = links
        check(src.get("SourcePageItem") == frame.get("Self") and ref_link.get("Source") == src.get("Self")
              and ref_link.findtext("Properties/Destination") == target.get("Self")
              and target.get("DestinationURL") == video["link"], (key, "watch link"))
    else:
        check(not sources and not links and not destinations, (key, "unexpected link"))
    colors = ET.fromstring(parts["Resources/Graphic.xml"])
    swatches = {c.attrib["Self"]: numbers(c.attrib["ColorValue"]) for c in colors.iter("Color") if c.get("Space") == "RGB"}
    expected = []
    for item in w["items"][1:]:
        fill, stroke = item.get("fill"), item.get("stroke")
        if fill and not channels(fill)[1]:
            continue
        if original or not stroke:
            expected.append((item, fill, stroke))
        else:
            # The 1.x package applied the opaque fill alpha to its stroke.
            # Native IDML retains the outline's own authored opacity.
            expected.extend([(item, fill, None), (item, None, stroke)])
    for item, (ref, fill, stroke) in zip(art, expected, strict=True):
        check(item.get("ContentType") == "Unassigned" and item.find("Image") is None, (key, item.attrib))
        check_paint(swatches, item, fill, stroke)
        if ref["kind"] == "rect":
            check(item.tag == "Rectangle", key)
            rectangle(item, ref, offset, 0 if original else turn)
        else:
            check(item.tag == "Polygon", key)
            geometry(item, ref["subpaths"], offset)
    check(not w["runs"] or len(list(art[-1].iter("GeometryPathType"))) == len(w["runs"]), key)
    return len(w["runs"])
