"""Check the sole display-list adjustment to the #2528 reference observations."""
import json
from verify import digest


def verify_tone(target, expected):
    """Prove the two host traces differ only in the upright flag of #2529."""
    data = (target / "annotations.ndjson").read_bytes()
    marker = b',"upright":true'
    before = []
    corrected = 0
    for raw in data.split(b"\n"):
        if raw and (row := json.loads(raw))["key"] == "vertical-zhi":
            (base,) = row["paint"]
            runs = base["ruby"]["runs"]
            assert base["text"] == "紅" and len(runs) == 2
            assert runs[1]["text"] == "ˊ" and runs[1]["upright"] is True
            assert next(s["ruby"]["runs"] for _, line in row["lines"] for s in line if "ruby" in s) == runs
            line, paint = raw.split(b'"paint":')
            assert paint.count(marker) == 1
            raw = line + b'"paint":' + paint.replace(marker, b"")
            corrected += 1
        before.append(raw)
    if corrected != 1 or digest(b"\n".join(before)) != expected:
        raise ValueError("the #2529 adjustment does not reproduce the pinned display trace")
    print("Verified the original reading pin and the upright tone of 紅.")
