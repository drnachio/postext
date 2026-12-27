#!/usr/bin/env python3
"""Validate the public books as the native command writes them.

  native-validators.py STORE COMMAND...

COMMAND is the start of a command line: `postext-native`. Each book is
written four times: a PDF that asks for PDF/A-2u and PDF/UA-1, one that asks
for PDF/A-4 and PDF/UA-2 (PDF 2.0), a fixed EPUB and a reflowable one. Each
PDF goes through veraPDF in both of its profiles, each EPUB through
EPUBCheck. A book set up for a press standard is written without it
(`--pdfx none`), which excludes PDF 2.0. A book set up to refuse a
conflict is written with the rule of the others, `fix`.

STORE/books.ndjson keeps one line for each book and STORE/summary.json the
counts of the books asked for. Run it again to go on: only the lines of the
same executable and options count.
The files themselves are removed, unless KEEP names a folder for those that
fail.

  JOBS=4    groups of books at once
  ONLY=a,b  the books whose path has one of these texts
  EVERY=10  one book of ten
  OFFLINE=1  leave a face that is in no book or cache to the one of the command
  CHECK=pdf or CHECK=epub  only these files

The exit code is 1 if a file is missing or fails. Passing is no proof of a
good reading order, of good alternate texts or of a press standard: veraPDF
has no profile for PDF/X.
"""
import concurrent.futures as futures
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
BOOKS = ROOT / "apps/web/public"
GROUP = 12
PDFS = {
    "archive": (["--pdfa", "2u", "--pdfua", "1"], ["2u", "ua1"]),
    "modern": (["--pdfa", "4", "--pdfua", "2"], ["4", "ua2"]),
}
PLAIN = ["--pdfx", "none", "--set", "pdfGeneration.archive.onConflict=fix"]
PLAIN += ["--offline"] if os.environ.get("OFFLINE") else []
EPUBS = ["fixed", "reflowable"]
WANTED = os.environ.get("CHECK", "pdf epub").split()
KEEP = os.environ.get("KEEP")
# Several Java machines run at once.
os.environ.setdefault("JAVA_TOOL_OPTIONS", "-XX:+UseSerialGC -Duser.language=en")


def books():
    only = os.environ.get("ONLY", "").split(",")
    found = sorted(str(p.relative_to(BOOKS)) for p in BOOKS.rglob("*.postext"))
    # The files of `designs` hold settings and no chapters.
    found = [k for k in found if "designs/" not in k]
    # A book that was renamed must not leave the check in silence.
    lost = [o for o in only if not any(o in k for k in found)]
    if lost:
        raise SystemExit(f"no book has {', '.join(lost)} in its path")
    found = [k for k in found if any(o in k for o in only)]
    return found[:: int(os.environ.get("EVERY", 1))]


def write(command, args, out):
    run = subprocess.run([*command, *args, "-o", str(out)], capture_output=True, text=True, cwd=ROOT)
    if run.returncode or not out.exists():
        return (run.stderr.strip() or f"exit {run.returncode}")[-300:]
    return None


def verapdf(flavour, paths):
    """The rules each file breaks, with the first place of each."""
    run = subprocess.run(
        ["verapdf", "--format", "json", "--maxfailuresdisplayed", "1", "--flavour", flavour, *map(str, paths)],
        capture_output=True, text=True,
    )
    found = {}
    try:
        jobs = json.loads(run.stdout)["report"]["jobs"]
    except (ValueError, KeyError):
        jobs = []
    for job in jobs:
        name = os.path.basename(job["itemDetails"]["name"])
        results = job.get("validationResult")
        if not results:
            error = job.get("taskException") or {}
            found[name] = [{"rule": "not validated", "at": str(error.get("exceptionMessage"))[:200]}]
            continue
        found[name] = [
            {
                "rule": f"{r['clause']}-{r['testNumber']}",
                "checks": r["failedChecks"],
                "at": (r["checks"][0].get("errorMessage") or r["description"])[:200] if r["checks"] else "",
            }
            for r in results[0]["details"]["ruleSummaries"]
            if r["ruleStatus"] == "FAILED"
        ]
    # A file that veraPDF does not report has not passed.
    return {p.name: found.get(p.name, [{"rule": "no report", "at": run.stderr[-200:]}]) for p in paths}


BATCH = """public class Batch {
  public static void main(String[] files) {
    for (String f : files) new com.adobe.epubcheck.tool.EpubChecker().run(new String[] {f, "--json", f + ".json"});
  }
}
"""


def epubcheck(paths):
    """The messages of each file. One Java machine reads them all when the
    installed script tells where its archive is, which takes half the time."""
    script = pathlib.Path(shutil.which("epubcheck")).read_text(errors="replace")
    jar = re.search(r'[^"\s]+epubcheck[^"\s]*\.jar', script)
    home = os.environ.get("JAVA_HOME") or next(iter(re.findall(r"JAVA_HOME:-([^}]+)}", script)), None)
    if jar:
        source = paths[0].parent / "Batch.java"
        source.write_text(BATCH)
        java = f"{home}/bin/java" if home else "java"
        subprocess.run([java, "-cp", jar[0], str(source), *map(str, paths)], capture_output=True)
    return {p.name: messages(p) for p in paths}


def messages(path):
    report = pathlib.Path(f"{path}.json")
    error = ""
    if not report.exists():
        run = subprocess.run(["epubcheck", str(path), "--json", str(report)], capture_output=True, text=True)
        error = run.stderr[-200:]
    try:
        data = json.loads(report.read_text())
    except (OSError, ValueError):
        return [{"rule": "no report", "at": error}]
    found = []
    for m in data["messages"]:
        if m["severity"] in ("FATAL", "ERROR", "WARNING"):
            place = (m.get("locations") or [{}])[0]
            at = f"{place.get('path')}:{place.get('line')} {m['message']}"[:200]
            count = len(m.get("locations") or [1]) + m.get("additionalLocations", 0)
            found.append({"rule": m["ID"], "severity": m["severity"], "checks": count, "at": at})
    return found


def group(command, keys):
    rows = {k: {"book": k, "checks": {}} for k in keys}
    with tempfile.TemporaryDirectory() as work:
        work = pathlib.Path(work)
        made = {}

        def make(key, n, what, args, kind):
            out = work / f"{n}-{what}.{kind}"
            error = write(command, [kind, str(BOOKS / key), *args], out)
            if error:
                rows[key]["checks"][what] = [{"rule": "not written", "at": error}]
            else:
                made[key, what] = out

        def judge(key, what, name, found):
            rows[key]["checks"][name] = found
            if found and KEEP:
                pathlib.Path(KEEP).mkdir(parents=True, exist_ok=True)
                out = made[key, what]
                shutil.copy(out, pathlib.Path(KEEP) / (key.replace("/", "_") + "." + out.name.split("-", 1)[1]))

        for n, key in enumerate(keys):
            if "pdf" in WANTED:
                for what, (args, _) in PDFS.items():
                    make(key, n, what, [*args, *PLAIN], "pdf")
            if "epub" in WANTED:
                for what in EPUBS:
                    make(key, n, what, ["--layout", what, *PLAIN[4:]], "epub")
        for what, (_, flavours) in PDFS.items():
            have = [k for k in keys if (k, what) in made]
            for flavour in flavours if have else []:
                found = verapdf(flavour, [made[k, what] for k in have])
                for k in have:
                    judge(k, what, flavour, found[made[k, what].name])
        flown = {pair: out for pair, out in made.items() if pair[1] in EPUBS}
        found = epubcheck(list(flown.values())) if flown else {}
        for (key, what), out in flown.items():
            judge(key, what, what, found[out.name])
    return list(rows.values())


def version(tool):
    run = subprocess.run([tool, "--version"], capture_output=True, text=True)
    return next((line for line in run.stdout.splitlines() if line.lower().startswith(tool)), "")


def main():
    store, *command = sys.argv[1:]
    store = pathlib.Path(store)
    store.mkdir(parents=True, exist_ok=True)
    tools = [t for t, kind in (("verapdf", "pdf"), ("epubcheck", "epub")) if kind in WANTED]
    for tool in tools:
        if not shutil.which(tool):
            raise SystemExit(f"{tool} is not installed")
    with open(shutil.which(command[0]) or command[0], "rb") as f:
        digest = hashlib.file_digest(f, "sha256")
    digest.update(json.dumps([command[1:], PDFS, PLAIN, WANTED]).encode())
    build = digest.hexdigest()[:16]
    lines = store / "books.ndjson"
    done = {}
    if lines.exists():
        for row in map(json.loads, lines.open()):
            if row["build"] == build:
                done[row["book"]] = row
    keys = books()
    todo = [k for k in keys if k not in done]
    print(f"{len(keys)} books, {len(keys) - len(todo)} of them done", flush=True)
    lock = threading.Lock()
    start = time.time()
    with lines.open("a") as out, futures.ThreadPoolExecutor(int(os.environ.get("JOBS", 4))) as pool:
        jobs = [pool.submit(group, command, todo[i : i + GROUP]) for i in range(0, len(todo), GROUP)]
        for job in futures.as_completed(jobs):
            with lock:
                for row in job.result():
                    row["build"] = build
                    done[row["book"]] = row
                    out.write(json.dumps(row, ensure_ascii=False) + "\n")
                out.flush()
    rows = [done[k] for k in keys]
    # The books outside ONLY and EVERY keep their lines.
    lines.write_text("".join(json.dumps(done[k], ensure_ascii=False) + "\n" for k in sorted(done)))
    counts, rules = {}, {}
    for row in rows:
        for name, found in row["checks"].items():
            c = counts.setdefault(name, {"files": 0, "passed": 0})
            c["files"] += 1
            c["passed"] += not found
            # EPUBCheck may give several messages of one rule: count the file once.
            for f in {f["rule"]: f for f in reversed(found)}.values():
                r = rules.setdefault(f"{name} {f['rule']}", {"files": 0, "first": row["book"], "at": f["at"]})
                r["files"] += 1
    commit = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, cwd=ROOT).stdout.strip()
    summary = {
        "commit": commit, "executable": build, "tools": [version(t) for t in tools], "books": len(rows),
        "checks": dict(sorted(counts.items())), "rules": dict(sorted(rules.items())),
    }
    (store / "summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=1) + "\n")
    print(json.dumps(summary, ensure_ascii=False, indent=1))
    print(round(time.time() - start), "s", file=sys.stderr)
    raise SystemExit(int(any(c["files"] != c["passed"] for c in counts.values()) or not counts))


if __name__ == "__main__":
    main()
