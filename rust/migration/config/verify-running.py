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


TITLE = "첫 번째 장"
GLYPHS = ["첫", "번", "째", "장"]
AUTHORED = {"explicit-header", "explicit-footer"}
CLEAN = {"default", "mixed", "body-only", "latin", "authored-coverage", "absent", "disabled"}


def require_lines(case):
    name = case["name"]
    legacy, native = case["view"], case["rust"]
    painted = [b for b in legacy["bands"] if b["text"]]
    assert len(painted) == len(native["bands"]), name
    expect_change = name in AUTHORED | {"repeated"}
    missing = name == "unavailable"
    if expect_change or missing:
        assert len(legacy["warnings"]) == 1, name
        assert legacy["found"] == [["Open Sans", 600, ["अ"] if missing else GLYPHS]], name
        assert len(native["warnings"]) == 1, name
        assert native["warnings"][0][:2] == ["missing-glyphs" if missing else "glyphFallback", 0], name
    else:
        assert not (legacy["found"] or legacy["warnings"] or native["warnings"]), name
    different = 0
    for a, b in zip(painted, native["bands"], strict=True):
        assert all(a[k] == b[k] for k in ("kind", "page", "text")), (name, a, b)
        assert b["missing"] == int(missing), (name, b)
        if expect_change and a["text"] == TITLE:
            assert a["font"].endswith("px Open Sans")
            assert {f[0] for f in b["faces"] if f[3].strip()} == {"Noto Sans KR"}
            different += 1
        else:
            assert abs(a["advance"] - b["advance"]) < 1e-6, (name, a, b)
            weight = 400 if a["font"].split()[0].endswith("px") else int(a["font"].split()[0])
            assert all(f[:3] == [a["font"].split("px ")[1], weight, weight] for f in b["faces"]), (name, a, b)
    assert different == (100 if name == "repeated" else int(expect_change)), name
    return different


def normalized(data):
    return {k: v for k, v in data.items() if k not in ("elapsedMs", "layoutMs")}


def require_commands(hosts):
    for host, cases in hosts.items():
        native = host == "rust"
        assert set(cases) == CLEAN | AUTHORED | {"unavailable", "weight-gap", "latin-heading"}
        for name, result in cases.items():
            label = (host, name)
            check, pdf = result["check"], result["pdf"]
            if host == "native":
                for op in ("check", "pdf"):
                    assert normalized(result[op]) == normalized(hosts["wasm"][name][op]), (label, op)
            gap = name == "weight-gap"
            failed = name in AUTHORED | {"unavailable"} or gap
            assert check["passed"] == (not failed) and check["exit"] == (3 if failed else 0), label
            assert pdf["exit"] == 0 and check["pages"] == pdf["pages"] == len(pdf["bands"]), label
            runs = [r for page in pdf["bands"] for area in page.values() for r in area]
            missing = sum(r["missing"] for r in runs)
            loss = name == "unavailable" or (name in AUTHORED and not native)
            assert missing == (4 if loss else 0), (label, missing)
            assert not (missing and check["passed"]), label
            if gap:
                [face] = check["fallbacks"]
                assert face == hosts["wasm"][name]["check"]["fallbacks"][0], label
                assert face["kind"] == "faceNotLoaded" and not face["expected"] and face["page"] == "1"
                assert face["requested"]["weight"] == 600 and face["resolved"]["weight"] == 700
                assert [w[0] for w in check["warnings"]] == ["fontFallback"]
                assert all(r["font"] == "NotoSansKR-Bold" for r in runs)
                assert "".join(r["text"] for r in pdf["bands"][0]["header"]) == TITLE
                continue
            if failed:
                [face] = check["fallbacks"]
                assert face["kind"] == "glyph" and not face["expected"] and face["page"] == "1", label
                assert "at" not in face and face["characters"] == GLYPHS and face["count"] == 4, label
                assert face["requested"] == dict(family="Open Sans", weight=600, style="normal")
                assert [w[0] for w in check["warnings"]] == ["missingGlyph" if native and loss else "glyphFallback"]
                if native and not loss:
                    assert face["resolved"]["family"] == "Noto Sans KR"
                    assert any("".join(r["text"] for r in area) == TITLE for p in pdf["bands"] for area in p.values())
                continue
            assert not (check["warnings"] or check["fallbacks"] or pdf["warnings"]), label
            headers = ["".join(r["text"] for r in p["header"]) for p in pdf["bands"]]
            if name in {"default", "mixed", "body-only", "authored-coverage"}:
                assert TITLE in headers, label
            if name in {"absent", "disabled"}:
                assert not any(headers), label
            assert runs, label
            for page in pdf["bands"]:
                for side, area in page.items():
                    expected = "NotoSansKR-Bold"
                    if name in {"body-only", "latin-heading"}:
                        expected = "NotoSansKR-Regular"
                    if name == "latin" or (name == "mixed" and side == "footer"):
                        expected = "OpenSans-SemiBold"
                    assert all(r["font"] == expected for r in area), (label, side, area)


def require(results, hosts):
    before = read(Path(__file__).resolve().parents[1] / "results/config/running-before.json")
    assert hosts["fonts"] == before["commands"]["fonts"], "different input fonts"
    assert {c["name"] for c in results} == CLEAN | AUTHORED | {"unavailable", "repeated"}
    changes = 0
    for case, old in zip(results, before["cases"], strict=True):
        assert all(case[k] == old[k] for k in ("name", "markdown", "config", "measure")), case["name"]
        assert case["view"]["pages"] == old["view"]["pages"]
        changes += require_lines(case)
    require_commands(hosts["hosts"])
    print("verified", len(results), "cases and 36 command pairs,", changes, "deliberate glyph substitutions")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("wasm", "addon", "rust", "commands", "out"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--require", action="store_true", help="enforce coverage and documented host differences")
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
    if args.require:
        require(results, hosts)
    with args.out.open("x", encoding="utf-8") as file:
        json.dump({"cases": results, "commands": hosts}, file, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
        file.write("\n")


if __name__ == "__main__":
    main()
