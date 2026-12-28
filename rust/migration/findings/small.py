"""The small layouts of `replay.mjs`: what the unit tests of 1.x compose.

    python3 migration/findings/small.py WORK CASES.jsonl

WORK takes a copy of packages/postext whose drivers write down every document
that has findings, and its quick tests run there. Of the layouts found, from
the shortest, each one is kept that has a kind seen in fewer than 60 others.
They are set in a pinned face that has their script: without one, 1.x sets the
box of the missing character and the native engine a face that has it.
"""
import collections
import glob
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
SCRIPTS = (("\u0620-\u06ff", "Amiri"), ("\uac00-\ud7a3", "Noto Serif KR"), ("\u0e00-\u0e7f", "Noto Serif Thai"),
           ("\u3041-\u30ff", "Noto Serif JP"), ("\u3000-\u303f\u4e00-\u9fff", "Noto Serif SC"))
CAPTURE = """
const capSeen = new Set<string>();
function capture(content: PostextContent, config: PostextConfig | undefined, doc: VDTDocument): void {
  const kinds = [...new Set([...(doc.warnings ?? []), ...(doc.contentWarnings ?? []), ...(doc.configWarnings ?? [])].map((w) => w.kind))];
  const { markdown, resources, ...rest } = content as any;
  if (!kinds.length || markdown.length > 40000 || Object.values(rest).some((v) => v !== undefined)) return;
  try {
    const row = JSON.stringify({ markdown, config: config ?? {}, resources: resources ?? [], kinds });
    if (capSeen.has(row) || row.length > 300000) return;
    capSeen.add(row);
    capAppend(process.env.CAPTURE + '/' + process.pid + '.jsonl', row + '\\n');
  } catch { /* a resource that names itself */ }
}
"""


def once(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new)


def capture(work):
    package = work / "packages/postext"
    source = ROOT / "packages/postext"
    package.mkdir(parents=True)
    for name in ("src", "icc", "scripts"):
        shutil.copytree(source / name, package / name)
    for name in ("vitest.config.ts", "package.json", "tsconfig.json"):
        shutil.copy(source / name, package)
    for name in ("dist", "node_modules"):
        (package / name).symlink_to((source / name).resolve())
    for other in source.parent.iterdir():
        if other.name != "postext":
            (package.parent / other.name).symlink_to(other)
    for name in ("node_modules", "apps", "rust", "docs", "cookbook"):
        (work / name).symlink_to((ROOT / name).resolve())
    drivers = package / "src/pipeline/build/drivers.ts"
    text = drivers.read_text(encoding="utf-8")
    text = once(text, "  const lap = perfLap();\n  // The tables and pictures", "  const content0 = content, config0 = config;\n  const lap = perfLap();\n  // The tables and pictures")
    text = once(text, "  return doc;\n}\n\n/** {@link buildDocumentGen} before the document-wide warnings", "  capture(content0, config0, doc);\n  return doc;\n}\n\n/** {@link buildDocumentGen} before the document-wide warnings")
    drivers.write_text("import { appendFileSync as capAppend } from 'node:fs';\n" + text + CAPTURE, encoding="utf-8")
    (work / "found").mkdir()
    # A test that reads its own sources can fail here; the layouts count.
    subprocess.run(["npx", "vitest", "run", "--maxWorkers=3"], cwd=package,
                   env={**os.environ, "POSTEXT_QUICK_TESTS": "1", "CAPTURE": str(work / "found")})


def faced(row, pinned):
    """The layout in faces that `openers/faces.mjs` has, for its script."""
    text = json.dumps(row, ensure_ascii=False)
    script = next((face for signs, face in SCRIPTS if re.search(f"[{signs}]", text)), None)

    def walk(node):
        if script and isinstance(node, dict) and node.get("kind") == "text":
            node["fontFamily"] = script
        for key, value in node.items() if isinstance(node, dict) else enumerate(node):
            if key == "fontFamily" and isinstance(value, str) and (script or value not in pinned):
                node[key] = script or "EB Garamond"
            elif isinstance(value, (dict, list)):
                walk(value)

    walk(row["config"])
    if script:
        for name in ("bodyText", "headings"):
            if isinstance(row["config"].setdefault(name, {}), dict):
                row["config"][name]["fontFamily"] = script
    return row


def main():
    pinned = set()
    for name in ("composed/named-faces.json", "openers/public-faces.json", "openers/recipe-faces.json"):
        faces = json.loads((ROOT / "rust/migration" / name).read_text(encoding="utf-8"))
        pinned.update(face["family"] for face in (faces["faces"] if isinstance(faces, dict) else faces))
    work, out = map(pathlib.Path, sys.argv[1:])
    work = work.resolve()
    if not (work / "found").exists():
        capture(work)
    found = {}
    for name in glob.glob(str(work / "found/*.jsonl")):
        for line in open(name, encoding="utf-8"):
            row = json.loads(line)
            kinds = row.pop("kinds")
            for resource in row["resources"]:
                resource.pop("createdAt", None)
                resource.pop("updatedAt", None)
            found[json.dumps(row, ensure_ascii=False)] = kinds
    seen, count = collections.Counter(), 0
    with open(out, "w", encoding="utf-8") as cases:
        for text in sorted(found, key=lambda t: (len(t), t)):
            if min(seen[k] for k in found[text]) >= 60:
                continue
            seen.update(found[text])
            row = faced(json.loads(text), pinned)
            locale = row["config"].get("locale")
            case = {"key": f"small/{count}", "locale": locale if isinstance(locale, str) else "en",
                    "chapters": [{"title": "Rules", "file": "rules.md", "markdown": row["markdown"]}],
                    "config": row["config"], "resources": row["resources"]}
            cases.write(json.dumps(case, ensure_ascii=False) + "\n")
            count += 1
    print(len(found), "layouts with findings,", count, "kept")


if __name__ == "__main__":
    main()
