"""Compare standalone Office Math XML, including run properties and whitespace."""
from collections import Counter
import json
import math
from pathlib import Path
import sys
import xml.etree.ElementTree as ET


def parsed(xml):
    if xml is None:
        return None
    return ET.fromstring('<root xmlns:m="urn:math" xmlns:w="urn:word">' + xml + '</root>')[0]


def why(a, b):
    if a is None or b is None:
        return None if a is b else 'extra' if a is None else 'missing'
    if a.tag != b.tag:
        return 'element ' + a.tag + '/' + b.tag
    if a.attrib != b.attrib:
        return 'attributes ' + a.tag
    if (a.text, a.tail) != (b.text, b.tail):
        return 'content ' + a.tag
    for x, y in zip(a, b):
        diff = why(x, y)
        if diff:
            return diff
    if len(a) != len(b):
        return 'length ' + a.tag
    return None


def percentiles(values):
    values.sort()
    return [values[math.ceil(q * len(values)) - 1] for q in (.50, .95, .99)]


def compare(src, dst):
    reference, candidate, changes = [], [], Counter()
    accepted, raw = 0, 0
    for i, (a, b) in enumerate(zip(map(json.loads, src), map(json.loads, dst), strict=True)):
        for field in ('tex', 'display', 'size'):
            if a[field] != b[field]:
                raise ValueError(f'input {i} differs on {field}')
        reference.append(a['ms'])
        candidate.append(b['ms'])
        accepted += a['omml'] is not None
        raw += a['omml'] == b['omml']
        diff = why(parsed(a['omml']), parsed(b['omml']))
        if diff:
            changes[diff] += 1
            print(json.dumps(dict(index=i, difference=diff, tex=a['tex'], display=a['display'],
                                  error=b.get('error')), ensure_ascii=False))
    if not reference:
        raise ValueError('empty control stream')
    print(json.dumps(dict(cases=len(reference), reference=accepted, exact=raw,
                          differing=changes.total(), reasons=changes,
                          host_ms=percentiles(reference), candidate_ms=percentiles(candidate))),
          file=sys.stderr)
    return bool(changes)


if __name__ == '__main__':
    with Path(sys.argv[1]).open() as left, Path(sys.argv[2]).open() as right:
        sys.exit(int(compare(left, right)))
