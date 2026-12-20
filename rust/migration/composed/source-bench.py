"""Record the same requests as the two pinned source and story controls."""
from argparse import ArgumentParser
import json
from pathlib import Path
import subprocess
from source import cases
from verify import BASE, traces


def summary(label, data):
    assert len(data) == 101
    ordered = sorted(data)
    print(label, *(ordered[i] for i in [50, 95, 99]))


def main():
    parser = ArgumentParser(description=__doc__)
    for name in ["out", "controls", "stories", "binary", "samples"]:
        parser.add_argument(name, type=Path)
    opt = parser.parse_args()
    hosts = ["wasm", "native"]
    blocks = {k: json.loads((BASE / f"fences-{k}.json").read_bytes())["rows"] for k in hosts}
    stories = {k: {x["key"]: x for x in map(json.loads, traces(BASE / f"stories-{k}.ndjson"))} for k in hosts}
    inputs = {x["key"]: x for x, _ in cases(opt.out, opt.controls, opt.stories)}
    request = "".join(json.dumps(inputs[key]) + "\n" for key in stories["native"])
    result = subprocess.check_output([opt.binary, "--time"], input=request.encode())
    for key, line in zip(stories["native"], result.splitlines(), strict=True):
        row = json.loads(line)
        assert row["key"] == key
        data = row["data"]
        print(key)
        for k in hosts:
            if key in blocks[k]:
                assert data["counts"] == blocks[k][key]["counts"]
                for name, samples in blocks[k][key]["timings"].items():
                    summary(k + "/" + name, samples)
            assert data["stories"] == stories[k][key]["count"]
            summary(k + "/plan", stories[k][key]["samples"])
        for name, samples in data["timings"].items():
            summary("rust/" + name, samples)
            print("  requests and bytes", *(sorted(data[k][name])[50] for k in ["allocations", "bytes"]))
    with opt.samples.open("xb") as file:
        file.write(result)


if __name__ == "__main__":
    main()
