"""Check resolved footnote options separately from body, caller and note flow."""
from column_notes import channels as positions, coverage as notes
from statement_pages import check, main


def channels(state):
    return {**positions(state), **{k: state[k] for k in ('resolved', 'configWarnings')}}


def coverage(key, host, direct, totals):
    notes(key, host, direct, totals)
    _, axis, requested, case = key.split('/')
    fallback = axis == 'horizontal' and requested == 'spread'
    mode = case.split('-')[0]
    if mode == 'default':
        mode = ('page' if fallback else 'spread') if requested == 'spread' else 'chapter'
    elif mode in ('inline', 'superscript'):
        mode = 'chapter'
    expected = ['column' if fallback else requested, mode]
    check(host['resolved'] == expected, (key, host['resolved'], expected))
    check(len(host['configWarnings']) == int(fallback), key)
    for name, state in [('reference', host), ('direct', direct)]:
        totals[name + 'Config'] += len(state['configWarnings'])
        totals[name + 'Spread'] += int(state['resolved'][0] == 'spread')


def verify(result):
    c = result['coverage']
    check(c['referenceConfig'] == c['directConfig'] == 48, c)
    check(c['referenceSpread'] == c['directSpread'] == 48, c)
    check(c['referenceNotes'] == c['directNotes'] == 864, c)
    check(c.get('directWrongIndex', 0) == c.get('referenceWrongIndex', 0) == 0, c)
    check(result['equal']['resolved'] == result['equal']['configWarnings'] == 192, 'resolution')


if __name__ == '__main__':
    main('modes', 96, channels, coverage, __doc__, verify)
