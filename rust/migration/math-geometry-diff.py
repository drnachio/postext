"""Compare exact page geometry and TeX paint independent of page layout."""
import argparse
import collections
import json
import math
import re
import sys


def rows(filename):
    with open(filename) as f:
        return [json.loads(row) for row in f]


def samples(cases):
    def stats(key):
        s = sorted(case[key] for case in cases)
        return [s[math.ceil(q*len(s))-1] for q in (.50,.95,.99)]
    return {k:stats(k) for k in ("coldMs","hotMs","layoutMs","pathsMs","pageMs","requests","bytes")
            if all(k in entry for entry in cases)}


def coords(paths):
    for path in paths:
        for token in re.findall(r"[A-Za-z]|[-+]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][-+]?\d+)?",path["d"]):
            yield token if token.isalpha() else float(token)


def paint(a,b):
    if [p["fill"] for p in a]!=[p["fill"] for p in b]:
        return "paths"
    if a==b:
        return ""
    from itertools import zip_longest
    for x,y in zip_longest(coords(a),coords(b)):
        if x!=y and not (isinstance(x,float) and isinstance(y,float) and abs(x-y)<1e-6):
            return "ink"
    return ""


def compare(left,right,page):
    a,b=rows(left),rows(right)
    diff=collections.Counter()
    failed=hits=0
    for i,(x,y) in enumerate(zip(a,b,strict=True)):
        assert (x["tex"],x.get("display",False))==(y["tex"],y.get("display",False))
        flags=[]
        if page:
            hits+=sum(len(l[6]) for l in y["lines"])
            if [r[:6] for r in x["lines"]]!=[r[:6] for r in y["lines"]]:
                flags.append("lines")
            if [r[6] for r in x["lines"]]!=[r[6] for r in y["lines"]]:
                flags.append("objects")
        else:
            hits+=len(y.get("paths",[]))
            if x.get("error")!=y.get("error"):
                flags.append("diagnostic")
            for k in ["widthPx","heightPx","ascentPx","depthPx","scale"]:
                if k not in y or abs(x[k]-y[k])>1e-8:
                    flags.append(k)
            if any(k not in y.get("viewBox",{}) or abs(z-y["viewBox"][k])>1e-7
                   for k,z in x["viewBox"].items()):
                flags.append("viewBox")
            ink=paint(x["paths"],y.get("paths",[]))
            if ink:
                flags.append(ink)
        if flags:
            diff.update(flags)
            failed+=1
            print(json.dumps({"index":i,"tex":x["tex"],"fields":flags},ensure_ascii=False))
    return {"projection":"page" if page else "formula","cases":len(a),"differing":failed,
            "fields":diff,"objects":hits,"reference":samples(a),"candidate":samples(b)}


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--page",action="store_true")
    parser.add_argument("reference")
    parser.add_argument("candidate")
    args=parser.parse_args()
    result=compare(args.reference,args.candidate,args.page)
    print(json.dumps(result),file=sys.stderr)
    sys.exit(1 if result["differing"] else 0)
