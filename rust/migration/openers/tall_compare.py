"""Verify caller numbers, text, source ranges and moves after splitting oversized notes."""
from collections import Counter
import re

from last_compare import main
from mixed import check
from note_anchors import capture
from tall_notes import coverage, definitions


def changes(key, left, right, counts):
    check(all(left[k] == right[k] for k in left if k not in ('pages', 'areas', 'notes', 'rows')), key)
    before, after = definitions(left), definitions(right)
    check(list(before) == list(after), key)
    renumbered = False
    for name in before:
        if before[name] == after[name]:
            continue
        # The second definition starts on a new spread. Its predecessor
        # is a continuation and does not consume another ordinal.
        check(name == 'm' and key.startswith('tall/spread/'), key)
        first, rest = before[name][0], before[name][1:]
        check(re.match(r'^[23]\u2002', first[0]), key)
        check(after[name] == [['1' + first[0][1:], first[1]], *rest], key)
        renumbered = True
    marker = False
    for a, b in zip(left['rows'], right['rows'], strict=True):
        check(all(a[k] == b[k] for k in a if k not in ('page', 'column', 'lines')), key)
        counts['movedBodyRows'] += (a['page'], a['column']) != (b['page'], b['column'])
        for x, y in zip(a['lines'], b['lines'], strict=True):
            check(x['source'] == y['source'], key)
            if x['text'] != y['text']:
                check(not marker and x['text'].endswith(('Road2.', 'Road3.')), key)
                check(x['text'][:-2] + '1.' == y['text'] and x['text'][-2] == before['m'][0][0][0], key)
                marker = True
    check(marker == renumbered, key)
    new_pages = len(right['pages']) - len(left['pages'])
    check(0 <= new_pages <= 4, key)
    counts['addedPages'] += new_pages
    counts['renumbered'] += renumbered
    counts['repaginated'] += new_pages > 0
    return dict(pages=[len(left['pages']), len(right['pages'])],
                parts=[len(left['notes']), len(right['notes'])], renumbered=renumbered)


def compare(before, after, baseline):
    a, left = capture(before, 'wasm', 64)
    b, right = capture(after, 'wasm', 64)
    check(a == capture(before, 'native', 64)[0] and b == capture(after, 'native', 64)[0], 'host parity')
    check(a['inputs'] == b['inputs'] == baseline['inputs'] and a['output'] == baseline['reference'], 'recording')
    check(list(left) == list(right), 'order')
    changed, counts, totals = {}, Counter(), Counter()
    for key in left:
        for i, (x, y) in enumerate(zip(left[key]['control'], right[key]['control'], strict=True)):
            coverage(key, x, y, totals)
            counts['states'] += 1
            if x != y:
                changed[key + ('/edit' if i else '/open')] = changes(key, x, y, counts)
    check(len(changed) == 114 and counts == Counter(states=128, addedPages=143, repaginated=103,
                                                  renumbered=11, movedBodyRows=110), counts)
    for metric in ('LowAreas', 'HighAreas', 'AboveTrim', 'Outside', 'WrongIndex', 'SourceGaps',
                   'LineOverlaps', 'BoxOverlaps'):
        check(totals['direct' + metric] == 0, metric)
    check(totals['referenceLines'] == totals['directLines'] == 3608, totals)
    print(counts, len(changed), 'changes')
    return dict(before=a, corrected=b, counts=counts, changes=changed)


if __name__ == '__main__':
    main(compare, __doc__)
