"""Settings that change the document tree and leave the painted pages alone.

unpainted.py TREES.jsonl PAGES.jsonl [...pairs]

TREES comes from the example `document_tree` and PAGES from `painted_pages`,
both for the same cases of `settings.py`. Every setting is compared with the
unchanged book of its group ("L base"). One line for each setting: how many
of its values are only in the tree, and the fields of the tree that change.
"""
import collections
import json
import sys


def changes(a, b, name, out):
    if type(a) is not type(b) or not isinstance(a, (dict, list)):
        if a != b:
            out.add(name)
    elif isinstance(a, dict):
        for key in a.keys() | b.keys():
            changes(a.get(key), b.get(key), key, out)
    elif len(a) != len(b):
        out.add(name + "[]")
    else:
        for x, y in zip(a, b):
            changes(x, y, name, out)


def main(files):
    pages, base, found = {}, {}, collections.defaultdict(list)
    for file in files[1::2]:
        for line in open(file):
            item = json.loads(line)
            pages[item["key"]] = item["pages"]
    for wanted in (True, False):
        for file in files[::2]:
            for line in open(file):
                key = line[8 : line.index('"', 8)] if wanted else None
                if wanted and not key.endswith(" base"):
                    continue
                item = json.loads(line)
                key, group = item["key"], item["key"].split(" ")[0]
                if wanted:
                    base[group] = item["tree"]
                elif key in pages and group in base and pages[key] == pages.get(group + " base"):
                    out = set()
                    changes(base[group], item["tree"], "", out)
                    if out:
                        found[key.split("=")[0]].append((key.partition("=")[2], out))
    for setting, values in sorted(found.items()):
        fields = sorted(set().union(*(v[1] for v in values)))
        print(f"{setting}  ({len(values)}: {values[0][0][:40]})  {' '.join(fields)[:160]}")


main(sys.argv[1:])
