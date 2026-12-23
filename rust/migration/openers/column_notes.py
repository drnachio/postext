"""Audit note anchors independently of note text, position and reserved areas."""
from collections import Counter
from statement_pages import check, main
from box_cuts import channels as boxes, coverage as ordinary


def channels(state):
    notes = state['notes']
    return {**boxes(state), 'citers': state['citers'], 'areas': state['areas'],
            'anchors': [[n['id'], n['index']] for n in notes],
            'placementOfNotes': [[n['page'], n['column'], n['frame']] for n in notes],
            'noteLines': [n['lines'] for n in notes]}


def coverage(key, host, direct, totals):
    ordinary(key, host, direct, totals)
    for name, state in [('reference', host), ('direct', direct)]:
        notes, citers = state['notes'], state['citers']
        check(notes and Counter(n['id'] for n in notes) == Counter(list(citers)), key)
        totals[name + 'Notes'] += len(notes)
        for n in notes:
            expected = citers[n['id']]
            if n['index'] != expected:
                totals[name + 'WrongIndex'] += 1
        check(all(any(r['index'] == i for r in state['rows']) for i in citers.values()), key)
        check(Counter(a for z in state['areas'] for a in z[3]) == Counter(list(citers)), key)
    if key.endswith('/note'):
        # The exact fixture in the original group recording.
        check(host['notes'][0]['lines'] == direct['notes'][0]['lines'], key)
        check(host['areas'] == direct['areas'] and host['rows'] == direct['rows'], key)


def verify(result):
    c = result['coverage']
    check(c['referenceNotes'] == c['directNotes'] == 200, c)
    check(c.get('directWrongIndex', 0) == c.get('referenceWrongIndex', 0) == 0, c)
    check(result['equal']['citers'] == result['equal']['anchors'] == 116, 'citing indices')


if __name__ == '__main__':
    main('notes', 58, channels, coverage, __doc__, verify)
