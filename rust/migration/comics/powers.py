"""Audit host-specific contour power deltas independently of either engine."""
from decimal import Decimal, localcontext
import json
from pathlib import Path
import sys


def verify(report):
    with localcontext() as context:
        for i in report["differences"]:
            if i["key"] != "pow contour":
                raise ValueError(f"unclassified difference at sample {i['i']}")
            x, y = Decimal(i["x"]), Decimal(i["y"])
            for digits in (65, 110):
                context.prec = digits
                if float(x**y) != i["actual"]:
                    raise ValueError(f"unexpected power at sample {i['i']}")
    return len(report["differences"])


if __name__ == "__main__":
    count = verify(json.loads(Path(sys.argv[1]).read_text()))
    print(f"{count} differing powers checked at two decimal precisions")
