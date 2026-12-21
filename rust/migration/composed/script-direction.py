"""Cross-check resolved levels and source order independently of legacy VDT omissions.

Use after arabic-lines.py. Never alters the original records or the strict report.
"""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
from verify import digest, traces

NEIGHBOURS = "853da04d4aaafd12110a5ba330a9456e99298712d910de5abeab47cbba1db28f"
CELLS = "52504e2a966fccc2635eeadc6299fd291e394adc412be68031c91782a919b0e8"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def verify(wasm, addon, native, cells):
    for path in (wasm, addon):
        require(digest(path.read_bytes()) == (CELLS if cells else NEIGHBOURS), f"{path} changed")
    result = Counter()
    seen = set()
    rows = (map(json.loads, traces(path)) for path in (wasm, native))
    for host, row in zip(*rows, strict=True):
        key = host["key"]
        require(key == row["key"] and key not in seen, key)
        seen.add(key)
        lines, actual = host["lines"], row["observed"]
        require(actual["ranges"] == [[l["start"], l["end"]] for l in lines], f"{key} ranges")
        prev = (-1, -1)
        inserted = set()
        for (n, gid), (a, b), level in zip(actual["glyphs"], actual["owners"], actual["levels"], strict=True):
            require(type(n) is int and 0 <= n < len(lines), f"{key} line")
            line = lines[n]
            start, end = line["start"], line["end"]
            if a == b:
                require(key in ("greek-ltr-narrow", "greek-rtl-narrow")
                        and n == 0 and n not in inserted and line["inserted"]
                        and line["text"] == actual["words"][n] == "Βιβλί-"
                        and a == end == lines[1]["start"] == 5
                        and level == line["levels"][-1], f"{key} generated hyphen")
                inserted.add(n)
                pos = (n, end - start)
                result["insertions"] += 1
            else:
                require(start <= a < b <= end, f"{key} glyph {gid} outside source")
                require(set(line["levels"][a-start:b-start]) == {level}, f"{key} level at {a}")
                pos = (n, line["visual"].index(a))
                result["authored"] += 1
            require(prev <= pos, f"{key} visual order at {a}")
            prev = pos
        require(inserted == {i for i, line in enumerate(lines) if line["inserted"]}, f"{key} missing hyphen")
        result["lines"] += len(lines)
    require((len(seen), result["authored"], result["insertions"]) ==
            ((112, 716, 0) if cells else (192, 2000, 2)), "incomplete glyph coverage")
    print(len(seen), "paragraphs", dict(result))


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    for name in ("wasm", "addon", "native"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--cells", action="store_true")
    verify(**vars(parser.parse_args()))
