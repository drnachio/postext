#!/usr/bin/env python3
"""Validate the JATS, BITS and PEF files of the public books against the
schemas of their standards, as the native command writes them.

    native-schemas.py FOLDER COMMAND... > report.json

COMMAND is the start of a command line: `postext-native`. FOLDER is a new or
empty folder for the files, which are removed after the check. `KEEP=folder`
keeps those that fail. The schemas are not in the repository:

  DTDS=folder   the unpacked DTDs with MathML 3 of JATS 1.4 (Publishing and
                Archiving) and of BITS 2.2, public domain, from
                https://public.nlm.nih.gov/projects/jats/. Publishing asks for
                the data of a journal, which a book without one cannot have.
                Archiving takes the same article without them
  PEF=folder    pef-2008-1.rng from braillespecs/pef, src/validation.
                See the pinned revision and checksum in CONFORMANCE.md.
                xmllint cannot read the XPath 2.0 of the two rules in
                pef-2008-1.sch, so this script counts the rows of each page and
                the signs of each row itself

A standard without its folder is not checked. ONLY and EVERY choose the books
as in native-validators.py, and JOBS (4) says how many are written at once.
OFFLINE=1 takes no font from the network. The report has the counts and, for
each kind of fault, how many books have it and the first one. The exit code is
1 if a file is missing or not valid.
"""
import concurrent.futures as futures
import importlib.util
import json
import math
import os
import pathlib
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("validators", pathlib.Path(__file__).with_name("native-validators.py"))
validators = importlib.util.module_from_spec(spec)
spec.loader.exec_module(validators)
DTDS, PEF, KEEP = (os.environ.get(name) for name in ("DTDS", "PEF", "KEEP"))


def schemas():
    """The options of xmllint for each format, one list for each run of it."""
    found = {}
    if DTDS:
        files = {p.name: str(p.resolve()) for p in pathlib.Path(DTDS).rglob("*.dtd") if "__MACOSX" not in p.parts}
        found["jats publishing"] = [["--dtdvalid", files["JATS-journalpublishing1-4-mathml3.dtd"]]]
        found["jats archiving"] = [["--dtdvalid", files["JATS-archivearticle1-4-mathml3.dtd"]]]
        found["bits"] = [["--dtdvalid", files["BITS-book2-2.dtd"]]]
    if PEF:
        found["pef"] = [["--relaxng", str(pathlib.Path(PEF).resolve() / "pef-2008-1.rng")]]
    if not found:
        raise SystemExit("name the folder of the schemas with DTDS or PEF")
    return found


def sizes(path):
    """The rules of pef-2008-1.sch: rows fit in their page and signs in their row."""
    faults = set()

    def visit(node, held):
        held = held | {k: int(v) for k, v in node.attrib.items() if k in ("rows", "cols", "rowgap")}
        gaps = [visit(child, held) for child in node]
        name = node.tag.rpartition("}")[2]
        if name == "page" and math.ceil(sum(gaps) / 4) + len(gaps) > held["rows"]:
            faults.add("Rule 1: rows do not fit within the defined page height")
        if name == "row" and len(node.text or "") > held["cols"]:
            faults.add("Rule 2: too many characters on row")
        return held.get("rowgap", 0)

    visit(ET.parse(path).getroot(), {})
    return sorted(faults)


def kind(message):
    """A message of xmllint without what is of one file only."""
    message = re.sub(r"^\S+?:\d+: ", "", message)
    message = re.sub(r"(ID|IDREF attribute \w+ references an unknown ID) \"?[^\" ]+\"?", r"\1 …", message)
    return re.sub(r"got \(.*", "got …", message).strip()[:220]


def check(command, folder, checks, key):
    result = {}
    for name, runs in checks.items():
        target, _, tags = name.partition(" ")
        out = folder / f"{key.replace('/', '_')}.{name.replace(' ', '-')}" / f"book.{'pef' if name == 'pef' else 'xml'}"
        out.parent.mkdir(parents=True)
        options = ["--offline"] if os.environ.get("OFFLINE") else []
        options += ["--tag-set", tags] if tags else []
        error = validators.write(command, [target, str(validators.BOOKS / key), *options], out)
        faults = [f"not written: {error}"] if error else []
        for options in [] if error else runs:
            run = subprocess.run(["xmllint", "--noout", "--nonet", *options, str(out)], capture_output=True, text=True, errors="replace")
            if run.returncode:
                said = run.stderr.splitlines()
                lines = [line for line in said if re.match(r"\S+?:\d+: (?!warning)", line)] or said[:1]
                faults += [kind(line) for line in lines]
        if name == "pef" and not error:
            faults += sizes(out)
        if faults and KEEP:
            shutil.copytree(out.parent, pathlib.Path(KEEP) / out.parent.name, dirs_exist_ok=True)
        shutil.rmtree(out.parent)
        result[name] = list(dict.fromkeys(faults))
    return key, result


def main():
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    folder, command = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2:]
    checks = schemas()
    totals = {name: {"books": 0, "valid": 0, "faults": {}} for name in checks}
    with futures.ThreadPoolExecutor(int(os.environ.get("JOBS", 4))) as pool:
        for n, (key, result) in enumerate(pool.map(lambda k: check(command, folder, checks, k), validators.books()), 1):
            for name, faults in result.items():
                total = totals[name]
                total["books"] += 1
                total["valid"] += not faults
                for fault in faults:
                    total["faults"].setdefault(fault, []).append(key)
            if n % 50 == 0:
                print(n, "books", file=sys.stderr)
    for total in totals.values():
        total["faults"] = [{"fault": fault, "books": len(keys), "first": keys[:3]}
                           for fault, keys in sorted(total["faults"].items(), key=lambda f: -len(f[1]))]
    print(json.dumps(totals, indent=1, ensure_ascii=False))
    raise SystemExit(any(t["valid"] < t["books"] for t in totals.values()))


if __name__ == "__main__":
    main()
