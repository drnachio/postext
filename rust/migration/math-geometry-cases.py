"""Make scale controls from math-cases.py without changing the reference."""
import argparse
import json
import sys

parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument("size",choices=["screen","small","print"])
parser.add_argument("--isolate",action="store_true",help="only the two cross-book label controls")
args=parser.parse_args()
em,cap,width={"screen":(16,20,480),"small":(11.25,13,180),"print":(300*8/72,50,1050)}[args.size]
for i,row in enumerate(sys.stdin):
    c=json.loads(row)
    if args.isolate and i not in (256,257):
        continue
    print(json.dumps({**c,"em":em,"containerWidthPx":width,"lineBoxPx":cap}))
