"""Audit continued definitions, their first callers and the physical print limits."""
from collections import Counter
import re
from box_cuts import coverage as body
from column_notes import channels as layout
from last_notes import collisions
from statement_pages import check, main


def definitions(state):
    result = {}
    for part in state['notes']:
        lines = result.setdefault(part['id'], [])
        lines.extend([row['text'], row['source']] for row in part['lines'])
    return result


def channels(state):
    return {**layout(state), 'definitions': definitions(state)}


def coverage(key, host, direct, totals):
    body(key, host, direct, totals)
    bottom = 195 if key.endswith('/previous') else 171
    for target, state in [('reference', host), ('direct', direct)]:
        notes, areas, citers = state['notes'], state['areas'], state['citers']
        check(set(citers) and set(citers) == {n['id'] for n in notes}, key)
        actual = Counter((n['page'], n['column'], n['id']) for n in notes)
        reserved = Counter((p, c, k) for p, c, _, ids in areas for k in ids)
        check(actual == reserved, (key, actual, reserved))
        totals[target + 'Definitions'] += len(citers)
        totals[target + 'Fragments'] += len(notes)
        totals[target + 'Continuations'] += len(notes) - len(citers)
        totals[target + 'WrongIndex'] += sum(n['index'] != citers[n['id']] for n in notes)
        totals[target + 'LowAreas'] += sum(r['y'] + r['height'] > bottom + .01 for _, _, r, _ in areas)
        totals[target + 'HighAreas'] += sum(r['y'] < 19.99 for _, _, r, _ in areas)
        for kind, count in collisions(state).items():
            totals[target + kind] += count
        for n in notes:
            check(n['lines'], key)
            for row in n['lines']:
                y = row['frame']['y']
                totals[target + 'Lines'] += 1
                totals[target + 'AboveTrim'] += y < -.01
                totals[target + 'Outside'] += y < 19.99 or y + row['frame']['height'] > bottom + .01
        for id_, lines in definitions(state).items():
            # Only the very first fragment starts with a generated marker.
            ranges = [s for _, s in lines]
            for a, b in zip(ranges, ranges[1:]):
                totals[target + 'SourceGaps'] += b[0] - a[1] != 1
            if key.endswith('/numbered') and id_ == 'n':
                numbers = re.findall(r'Cape(\d{3})\.', ' '.join(t for t, _ in lines))
                check(list(map(int, numbers)) == list(range(1, 301)), (key, target, 'numbered words'))


def verify(result):
    c = result['coverage']
    for target in ['reference', 'direct']:
        for metric in ('LowAreas', 'HighAreas', 'AboveTrim', 'Outside', 'WrongIndex', 'SourceGaps',
                       'LineOverlaps', 'BoxOverlaps', '/float-convergence'):
            check(c.get(target + metric, 0) == 0, (target, metric))
        check(c[target + 'Definitions'] == 256 and c[target + 'Continuations'] > 0, c)
    check(result['equal']['definitions'] == 128, 'line contents and source offsets')


if __name__ == '__main__':
    main('tall', 64, channels, coverage, __doc__, verify)
