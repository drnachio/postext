"""Record the two JS renderer measurements and uncached Rust work."""
import json
import sys


def rows(name):
    with open(name) as f:
        return [json.loads(row) for row in f]


a,b,c=map(rows,sys.argv[1:])
samples=[]
for x,y,z in zip(a,b,c,strict=True):
    assert all(x.get(k)==y.get(k)==z.get(k) for k in ("tex","display","occurrences"))
    samples.append([x["coldMs"],x["hotMs"],y["coldMs"],y["hotMs"],
                    z["layoutMs"],z["pathsMs"],z["coldMs"],z["requests"],z["bytes"]])
result=dict(count=len(samples),columns=["wasmColdMs","wasmHotMs","addonColdMs","addonHotMs",
            "rustLayoutMs","rustPathsMs","rustCombinedMs","rustLayoutRequests","rustLayoutBytes"],
            samples=samples)
print(json.dumps(result,separators=(",",":")))
