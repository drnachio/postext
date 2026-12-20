"""Verify the caller-owned named font profile before native measurement."""
from collections import Counter
import json
from pathlib import Path
from verify import BASE, digest


def manifest(target):
    raw = Path(__file__).with_name("named-faces.json").read_bytes()
    if raw != (target / "named-faces.json").read_bytes():
        raise ValueError("the host and native registration manifests differ")
    pins = dict(row.split()[::-1] for row in (BASE / "named.sha256").read_text().splitlines())
    if digest(raw) != pins["named-faces.json"]:
        raise ValueError("registration profile differs from the original capture")
    return raw


def verified_input(profile, cache):
    """Send only verified bytes, in manifest order, with no second file read."""
    spec = json.loads(profile)
    if spec["version"] != 1:
        raise ValueError("unsupported font profile")
    dirs = {"cli": Path(__file__).resolve().parents[3] / "packages/postext-cli/fonts", "cache": cache}
    payload = bytearray(profile)
    for face in spec["faces"]:
        path = dirs[face["origin"]] / face["file"]
        raw = path.read_bytes()
        if len(raw) != face["bytes"] or digest(raw) != face["sha256"]:
            raise ValueError(f"{face['file']} differs from the pinned face")
        payload.extend(raw)
    return payload


def inventory(profile, observed):
    size = len(json.loads(profile)["faces"])
    used, losses, issues = set(), [], Counter()
    direct = total = 0
    for row in observed:
        cover = row["coverage"]
        if cover["registered"] != size:
            raise ValueError(f"registration count changed in {row['key']}")
        for selection in cover["selected"]:
            ordinal = selection["ordinal"]
            if ordinal < 0 or ordinal >= size:
                raise ValueError(f"unexpected registered face {ordinal}")
            used.add(ordinal)
        issues.update(cover["diagnostics"])
        if cover["allMissing"]:
            losses.append(row["key"])
        direct += len(cover["missing"])
        total += cover["allMissing"]
    unused = sorted(set(range(size)) - used)
    print(size, "registrations,", len(used), "selected on text runs,", len(unused), "others")
    print(len(losses), "documents with missing glyphs,", direct, "in text runs,", total, "including objects")
    return dict(documents=len(observed), registered=size, unused=unused, missing=losses,
                directMissing=direct, allMissing=total, diagnostics=dict(issues))
