"""Identify the cutoff of the delivered prefix before a direct citation."""
from box_cuts import coverage as basics
from closing_insets import channels as layout
from last_notes import collisions
from statement_pages import check, main
from tall_notes import definitions


def channels(state):
    return {**layout(state), 'definitions': definitions(state)}


def coverage(key, host, direct, totals):
    basics(key, host, direct, totals)
    _, mode, kind = key.split('/')
    totals[mode + 'Equal'] += host == direct
    totals[kind + 'Stories'] += 1
    totals[kind + 'Matched'] += host == direct
    for target, state in [('reference', host), ('direct', direct)]:
        check(not state['boxes'] and not state['objects'], key)
        totals[target + 'Columns'] += len(state['columns'])
        totals[target + 'Notes'] += len(state['notes'])
        for what, count in collisions(state).items():
            totals[target + what] += count
        check(set(state['citers']) == {n['id'] for n in state['notes']}, (key, 'note set'))
        for note in state['notes']:
            check(note['index'] == state['citers'][note['id']], (key, 'caller'))
        check(all(19.99 <= r['y'] and r['y'] + r['height'] <= 142.01
                  for _, _, r, _ in state['areas']), (key, 'outside'))


if __name__ == '__main__':
    main('directnotes', 128, channels, coverage, __doc__)
