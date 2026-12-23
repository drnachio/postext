"""Audit the end of a multi-column band, including cuts inside the last box."""
from box_cuts import coverage as body
from column_notes import channels as positions
from last_notes import collisions
from statement_pages import check, main
from tall_notes import definitions


def channels(state):
    return {**positions(state), 'columns': [c[:3] for c in state['columns']],
            'used': [c[3] for c in state['columns']]}


def coverage(key, host, direct, totals):
    body(key, host, direct, totals)
    _, mode, prefix, _ = key.split('/')
    columns = 3 if prefix == 'triple' else 2
    totals[mode + 'Equal'] += host == direct
    totals[mode + 'States'] += 1
    for target, state in [('reference', host), ('direct', direct)]:
        check(state['boxes'] and len(state['columns']) == columns * len(state['pages']), key)
        totals[target + 'Columns'] += len(state['columns'])
        totals[target + 'Notes'] += len(state['notes'])
        for kind, count in collisions(state).items():
            totals[target + kind] += count
        for n in state['notes']:
            check(n['index'] == state['citers'][n['id']], key)
        check(all(19.99 <= r['y'] and r['y'] + r['height'] <= 171.01 for _, _, r, _ in state['areas']), key)
    check(definitions(host) == definitions(direct), (key, 'definition text or source'))


if __name__ == '__main__':
    main('tailbands', 128, channels, coverage, __doc__)
