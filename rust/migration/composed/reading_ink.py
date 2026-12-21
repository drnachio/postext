"""Audit pronunciation geometry separately from page and line projection."""
from collections import Counter
import json
from itertools import zip_longest
from compare import difference
from verify import traces


def font(css):
    # The CSS shorthand has normal weight (400) when it is omitted.
    return "400 " + css if css.split()[0].endswith("px") else css


def readings(row, host_changes):
    """Use the host's line segments and confirm that the display list kept them."""
    paint = iter(s for s in row["paint"] if "ruby" in s)
    for _, line in row["lines"]:
        at = 0
        start = 0
        for s in line:
            if "ruby" in s:
                r = s["ruby"]
                drawn = next(paint)
                assert drawn["text"] == s["text"]
                change = difference(r["runs"], drawn["ruby"]["runs"])
                if change:
                    host_changes.append((row["key"], *change))
                runs = [dict(text=g["text"], dx=g["dx"], dy=g["dy"], font=font(g["fontString"]),
                             upright=g.get("upright", False), color=r.get("color", drawn["color"]).upper())
                        for g in r["runs"]]
                yield dict(base=s["text"], text=r["text"], group=r.get("group", False), id=r.get("id"),
                           jukugo=r.get("jukugo", False), side=r["position"], baseWidth=r["baseWidth"],
                           rtWidth=r["rtWidth"], start=start, at=at, width=s["width"],
                           inset=s.get("inkOffset", 0), tracking=s.get("tracking", 0), runs=runs)
            start += s["width"]
            at += len(s["text"].encode("utf-16-le")) // 2
    assert next(paint, None) is None


def audit(target, rows):
    counts = Counter()
    failures = []
    host_changes = []
    keys = {row["key"] for row in rows}
    trace = (record for record in map(json.loads, traces(target / "annotations.ndjson")) if record["key"] in keys)
    for origin, new in zip(trace, rows, strict=True):
        name = origin["key"]
        assert new["key"] == name
        pairs = zip_longest(readings(origin, host_changes), new["readings"])
        for i, (host, native) in enumerate(pairs):
            counts["expected"] += int(host is not None)
            counts["placed"] += int(native is not None)
            if native:
                counts["runs"] += len(native["runs"])
                counts["glyphs"] += native["glyphs"]
                counts["missing"] += native["missing"]
                counts["ink"] += int(bool(native["ink"]))
            if not host or not native:
                failures.append((name, i, "attached", bool(host), bool(native)))
                continue
            before = len(failures)
            for k, expected in host.items():
                # Legacy interchange omits identifiers on non-JIS readings.
                if k == "id" and expected is None:
                    continue
                mismatch = difference(expected, native[k], k)
                if mismatch:
                    failures.append((name, i, *mismatch))
            if native["missing"] or not native["ink"] or not native["glyphs"]:
                failures.append((name, i, "ink", "visible", native["missing"]))
            if len(failures) == before:
                counts["equal"] += 1
    print("Pronunciations", dict(counts))
    return dict(counts=counts, differences=failures, hostChanges=host_changes)
