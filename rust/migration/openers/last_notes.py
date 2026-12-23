"""Detect terminal note collisions and protect both the definition and the caller."""
from collections import Counter
from note_cuts import channels, coverage as carry, intersects
from statement_pages import check, main


def collisions(state):
    counts = Counter()
    for page, column, area, ids in state['areas']:
        body = [l['frame'] for r in state['rows'] if r['page'] == page for l in r['lines']]
        notes = [l['frame'] for n in state['notes'] if n['page'] == page and n['column'] == column and n['id'] in ids
                 for l in n['lines']]
        if any(intersects(r, l) for r in body for l in notes):
            counts['LineOverlaps'] += 1
        if any(intersects(box['frame'], area) for box in state['boxes'] if box['page'] == page):
            counts['BoxOverlaps'] += 1
    return counts


def coverage(key, host, direct, totals):
    carry(key, host, direct, totals)
    for name, state in [('reference', host), ('direct', direct)]:
        for kind, count in collisions(state).items():
            totals[name + kind] += count


def verify(result):
    c = result['coverage']
    check(c['referenceNotes'] == c['directNotes'] == 256, c)
    for target in ['reference', 'direct']:
        for metric in ('Overlaps', 'LineOverlaps', 'BoxOverlaps', 'WrongIndex', '/float-convergence'):
            check(c.get(target + metric, 0) == 0, (target, metric))
    check(result['equal']['citers'] == result['equal']['anchors'] == 128, 'caller')
    for axis in ['single', 'double', 'vertical', 'spread']:
        check(f'last/{axis}/full/open' not in result['different'], axis)


if __name__ == '__main__':
    main('last', 64, channels, coverage, __doc__, verify)
