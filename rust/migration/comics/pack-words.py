"""Verify or reproduce the read-only CJK word cost table from ICU 78.3."""
from argparse import ArgumentParser
from collections import defaultdict
from hashlib import sha256
from pathlib import Path
from struct import pack, pack_into

ROOT = Path(__file__).resolve().parents[2] / "crates/engine/data"
INPUTS = {
    "cjdict.txt": "e73fd72048981d0cc13e9dc436a7eaba07ffb6eff58c8a59dc75c1df746663a0",
    "LICENSE": "e55522d81edc687a341a4411e0776e54ca654e90147f354a90458aaced4116af",
}


def source(path):
    data = path.read_bytes()
    if sha256(data).hexdigest() != INPUTS[path.name]:
        raise ValueError(f"{path.name} differs from ICU 78.3")
    return data.decode("utf-8-sig").splitlines()


def notices(header, license_lines):
    # Keep the Unicode notice and all notices from the distribution of
    # the dictionary itself, including TaBE, Libtabe and IPADIC.
    first = license_lines.index("SPDX-License-Identifier: Unicode-3.0")
    prefix = ["Postext CJK word costs", "",
              "Derived from ICU 78.3, icu4c/source/data/brkitr/dictionaries/cjdict.txt",
              "https://github.com/unicode-org/icu/tree/release-78.3", ""]
    lines = prefix + license_lines[:first+1] + [""] + header
    return ("\n".join(s.expandtabs(4).rstrip() for s in lines).rstrip() + "\n").encode()


def compress(lines):
    # Two-level table indexed by the bytes of the initial BMP character.
    # Offsets and counts are little-endian. Suffixes are big-endian so
    # byte comparison gives Unicode order, with cost as the final byte.
    starts = defaultdict(lambda: defaultdict(dict))
    for line in lines:
        word, cost = line.split("\t")
        if not (1 <= len(word) <= 20 and all(ord(ch) < 65536 for ch in word) and 0 <= int(cost) < 255):
            raise ValueError(word)
        bucket = starts[ord(word[0])][len(word)]
        suffix = word[1:].encode("utf-16-be")
        if suffix in bucket:
            raise ValueError("duplicate " + word)
        bucket[suffix] = int(cost)
    out = bytearray(256 * 4)
    for page in sorted({cp >> 8 for cp in starts}):
        base = len(out)
        pack_into("<I", out, 4 * page, base)
        out.extend(bytes(257 * 4))
        for index in range(256):
            pack_into("<I", out, base + 4 * index, len(out))
            sizes = starts.get(256 * page + index)
            if not sizes:
                continue
            out.append(sizes.get(1, {}).get(b"", 255))
            for length, records in sorted(sizes.items()):
                if length == 1:
                    continue
                out.extend(pack("<BH", length, len(records)))
                for suffix, cost in sorted(records.items()):
                    out.extend(suffix)
                    out.append(cost)
        pack_into("<I", out, base + 256 * 4, len(out))
    return out


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path, help="directory with cjdict.txt and LICENSE")
    parser.add_argument("--out", type=Path, help="fresh output directory, omit to verify the committed files")
    args = parser.parse_args()
    lines = source(args.input / "cjdict.txt")
    license_lines = source(args.input / "LICENSE")
    header = next(i for i, line in enumerate(lines) if line.strip() and not line.lstrip().startswith("#"))
    data = {"cj-words.bin": compress(lines[header:]),
            "CJ_WORDS_LICENSE.txt": notices(lines[:header], license_lines)}
    for name, blob in data.items():
        print(name, len(blob), sha256(blob).hexdigest())
        if args.out:
            with (args.out / name).open("xb") as stream:
                stream.write(blob)
        elif (ROOT / name).read_bytes() != blob:
            raise ValueError(f"mismatch in {name}")
