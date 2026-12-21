"""Join the two public host projections, direct Rust measurements and command evidence."""
import argparse
import json
from pathlib import Path


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def costs(samples):
    assert len(samples) == 101
    times = sorted(samples)
    return "/".join(f"{times[i]:.6f}" for i in [50, 95, 99])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("wasm", "addon", "rust", "commands", "out"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    hosts = read(args.commands)
    results = []
    for left, right, native in zip(*map(rows, (args.wasm, args.addon, args.rust)), strict=True):
        name = left["name"]
        assert name == native["name"]
        times = {host: row.pop("cost", {}) for host, row in [("wasm", left), ("addon", right)]}
        assert left == right, name
        assert left["view"]["pages"] == native["view"]["pages"], name
        if left["measure"]:
            times["rust"] = native["cost"]
            print(name, *(costs(times[h]["compose"]) for h in ("wasm", "addon")),
                  *(costs(times["rust"]["times"][k]) for k in ("compose", "edit")))
        results.append({**left, "rust": native["view"], "cost": times})
    assert len(results) == 11 and {k for k in hosts["hosts"]} == {"wasm", "native", "rust"}
    assert all(len(group) == 12 for group in hosts["hosts"].values())
    with args.out.open("x", encoding="utf-8") as file:
        json.dump({"cases": results, "commands": hosts}, file, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
        file.write("\n")


if __name__ == "__main__":
    main()
