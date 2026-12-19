"""List tracked components, dependencies and host API candidates at one revision.

Run with Python 3.11+ from the repository root. Read only Git objects, so the
inventory is independent of installed packages, ignored files and local edits.
"""
from collections import Counter, defaultdict
import json
from pathlib import PurePosixPath as Path
import re
import subprocess
import sys
import tomllib

revision = sys.argv[1] if len(sys.argv) > 1 else "HEAD"
commit = subprocess.check_output(["git", "rev-parse", "--verify", revision + "^{commit}"], text=True).strip()
tree = subprocess.check_output(["git", "ls-tree", "-r", "--name-only", commit], text=True).splitlines()
manifests = ("Cargo.toml", "package.json", "pyproject.toml")
features = {
    "canvas": r"\b(?:CanvasRenderingContext2D|OffscreenCanvas|HTMLCanvasElement|Path2D|DOMMatrix|ImageData)\b|\.(?:getContext|measureText)\(",
    "dom": r"\b(?:document\.(?:createElement|fonts|body|querySelector)|window\.|HTMLElement|DOMParser|FontFace\(|ResizeObserver|customElements\.)",
    "wasm": r"\b(?:WebAssembly\.|readyWasmInstance\(|ensureWasmInstance\(|getNativeBatchExports\()",
    "host": r"""['"](?:node:|bun:|@napi-rs/)|\b(?:Bun\.|subprocess\.|std::process::Command|\.spawn\(|fetch\()""",
    "unsafe": r"\bunsafe\b",
}
patterns = {key: re.compile(value) for key, value in features.items()}
test = re.compile(r"/(?:__tests__|tests|__bench__)/|\.(?:bench|test|spec)\.|/test_[^/]+\.py$")
roots = sorted({str(Path(p).parent) for p in tree if re.fullmatch(
    r"(?:packages/postext[^/]*|rust/crates/[^/]+|rust/bench)/(?:Cargo.toml|package.json|pyproject.toml)", p)})
files = [p for p in tree if (p.endswith((".ts", ".tsx", ".rs", ".py", ".mjs", ".js", ".wasm") + manifests)
         and any(p.startswith(root + "/") for root in roots))]

def contents(paths):
    with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as git:
        for path in paths:
            git.stdin.write(f"{commit}:{path}\n".encode())
            git.stdin.flush()
            _, kind, size = git.stdout.readline().split()
            assert kind == b"blob"
            data = git.stdout.read(int(size))
            assert git.stdout.read(1) == b"\n"
            yield path, data
        git.stdin.close()

def manifest(path, data):
    if path.endswith("package.json"):
        obj = json.loads(data)
        return {key: obj[key] for key in ("dependencies", "peerDependencies", "optionalDependencies") if obj.get(key)}
    obj = tomllib.loads(data.decode())
    if path.endswith("pyproject.toml"):
        return {"dependencies": obj["project"].get("dependencies", [])}
    return {key: obj[key] for key in ("dependencies", "features", "target") if obj.get(key)}

def inventory():
    parts = {root: {"modules": defaultdict(Counter), "candidates": defaultdict(list)} for root in roots}
    for path, data in contents(files):
        root = next(r for r in roots if path.startswith(r + "/"))
        rel = path[len(root) + 1:]
        component = parts[root]
        if rel in manifests:
            component["manifest"] = manifest(path, data)
            continue
        if test.search(path):
            component["testFiles"] = component.get("testFiles", 0) + 1
            continue
        if not rel.startswith("src/"):
            continue
        name = rel.split("/")[1] if rel.count("/") > 1 else "."
        module = component["modules"][name]
        if ".generated." in rel or rel.endswith((".wasm", ".d.ts")):
            module["generatedOrBinaryBytes"] += len(data)
            continue
        source = data.decode()
        module["files"] += 1
        module["lines"] += len(source.splitlines())
        for key, pattern in patterns.items():
            found = pattern.search(source)
            if found:
                line = source.count("\n", 0, found.start()) + 1
                component["candidates"][key].append(f"{rel}:{line}")
    return {"revision": commit, "trackedBundles": sum(p.endswith(".postext") for p in tree), "components": parts}

print(json.dumps(inventory(), indent=2, sort_keys=True))
