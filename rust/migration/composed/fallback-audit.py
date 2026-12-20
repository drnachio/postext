"""Report every changed line in the original late fallback experiment."""
from argparse import ArgumentParser
import json
from pathlib import Path
from compare import difference
from layout import lines
from verify import BASE, digest, traces


def read(path):
    rows = list(map(json.loads, traces(path)))
    by_key = {r["key"]: r for r in rows}
    assert len(rows) == len(by_key)
    return by_key


def check_paragraphs(path):
    baseline = read(BASE / "fallback-stacks.ndjson")
    now = read(path)
    assert list(now) == list(baseline)
    for name, row in now.items():
        old = baseline[name]
        for k in ("registered", "source"):
            assert row[k] == old[k]
        for field in ("times", "requests", "bytes"):
            assert all(len(row[field][k]) == 101 for k in ("fresh", "retained"))
        assert sum(line["missing"] for line in row["lines"]) == int(name == "absent")
        if not any(line["missing"] for line in old["lines"]):
            assert row["lines"] == old["lines"]
    assert now["early"]["lines"] == now["late"]["lines"] == now["ordered"]["lines"]
    assert now["mixed"]["lines"] == now["long"]["lines"]
    assert {run[0] for line in now["long"]["lines"] for run in line["runs"]} == {
        "Latin", "Arabic", "Hebrew", "Indic", "Thai", "Japanese", "Books"}


def frames(layout):
    return {(page["index"], frame["name"]): lines(frame)
            for page in layout["pages"] for frame in page["frames"]}


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("named", type=Path)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("paragraphs", type=Path)
    opt = parser.parse_args()
    check_paragraphs(opt.paragraphs)
    for pin in (BASE / "named.sha256").read_text().splitlines():
        expected, file = pin.split()
        assert digest((opt.named / file).read_bytes()) == expected
    ref = read(opt.named / "expected.ndjson")
    old = read(opt.before)
    baseline = read(BASE / "named-rust.ndjson")
    now = read(opt.after)
    assert list(ref) == list(old) == list(now) == list(baseline)
    for key in ref:
        previous = old[key]["coverage"]
        current = now[key]["coverage"]
        assert previous == baseline[key]["coverage"]
        assert current["registered"] == previous["registered"]
        assert not current["missing"] and current["allMissing"] == 0
        if not previous["allMissing"]:
            assert current == previous and now[key]["layout"] == old[key]["layout"], key
            continue
        a, b, c = [frames(source[key]["layout"]) for source in (ref, old, now)]
        assert list(a) == list(b) == list(c)
        for pos in a:
            if difference(b[pos], c[pos]):
                report = dict(key=key, page=pos[0], frame=pos[1], host=a[pos], before=b[pos], after=c[pos])
                print(json.dumps(report, ensure_ascii=False, separators=(",", ":")))


if __name__ == "__main__":
    main()
