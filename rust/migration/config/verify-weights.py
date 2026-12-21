"""Verify every static face and record the time for a 24,000-query sweep."""
import argparse
import json
from pathlib import Path


def timed(record):
    ms = record["ms"]
    assert len(ms) == 101 and min(ms) > 0
    return "/".join(f"{sorted(ms)[i]:.6f}" for i in [50, 95, 99])


def verify(js, addon, native, publication):
    assert js["sets"] == addon["sets"] and js["queries"] == addon["queries"]
    expected = js["indices"]
    assert len(expected) == 24000 and expected == addon["indices"]
    actual = native["indices"]
    assert len(actual) == len(expected)
    shape = 0
    matches = 0
    for family, cuts in enumerate(js["sets"]):
        for style in range(2):
            start = (family * 2 + style) * 1000
            for weight in range(1, 1001):
                at = start + weight - 1
                nearest = min(range(len(cuts)), key=lambda i: ((cuts[i] < 0) != bool(style), abs(abs(cuts[i]) - weight)))
                target = expected[at] if publication else nearest
                assert actual[at] == target, (cuts, style, weight, actual[at], target)
                if weight in js["queries"]:
                    assert native["placed"][shape] == native["extended"][shape] == actual[at], (cuts, style, weight)
                    shape += 1
                    matches += actual[at] == expected[at]
    assert shape == len(native["placed"]) == len(native["extended"]) == 576
    assert len(native["requests"]) == len(native["bytes"]) == 101
    assert not any(native["requests"]) and not any(native["bytes"])
    print("Direct", sum(a == b for a, b in zip(actual, expected, strict=True)), "/", len(actual))
    print("Shaped primary and late fallback", matches, "/", shape, "each")
    print("WASM host", timed(js), "addon host", timed(addon), "native", timed(native))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ["wasm", "addon", "native", "out"]:
        parser.add_argument(key, type=Path)
    parser.add_argument("--publication", type=Path, help="also verify the publication policy against the CSS oracle")
    args = parser.parse_args()

    def read(path):
        return json.loads(path.read_text(encoding="utf-8"))

    js, addon, native = map(read, [args.wasm, args.addon, args.native])
    verify(js, addon, native, False)
    result = dict(oracle=js, addonMs=addon["ms"], nearest=native)
    if args.publication:
        baseline = read(Path(__file__).resolve().parents[1] / "results/config/weights-before.json")
        for key in ["sets", "queries", "indices"]:
            assert js[key] == baseline["oracle"][key]
        for key in ["indices", "placed", "extended"]:
            assert native[key] == baseline["nearest"][key]
        result["publication"] = read(args.publication)
        verify(js, addon, result["publication"], True)
    with args.out.open("x", encoding="utf-8") as file:
        json.dump(result, file, allow_nan=False, separators=(",", ":"))
        file.write("\n")


if __name__ == "__main__":
    main()
