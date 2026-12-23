"""Check cut eligibility, placement details and later lines after editing a callout."""
import sys
from statement_pages import channels as layout, check, main


def channels(state):
    return {**layout(state), **{k: state[k] for k in ('objects', 'content', 'placement')}}


def coverage(key, host, direct, totals):
    for group, state in [('reference', host), ('direct', direct)]:
        check(state['tables'] == [], key)
        totals[group + 'Boxes'] += len(state['boxes'])
        totals[group + 'Pages'] += len(state['pages'])
        totals[group + 'Objects'] += len(state['objects'])
        for event in state['content'] + state['placement']:
            totals[group + '/' + event['kind']] += 1
    totals['samePayloads'] += int(host['placement'] == direct['placement'] and host['content'] == direct['content'])


if __name__ == '__main__':
    if '--columns' in sys.argv:
        sys.argv.remove('--columns')
        main('columns', 128, channels, coverage, __doc__)
    elif '--nested' in sys.argv:
        sys.argv.remove('--nested')
        main('nested', 128, channels, coverage, __doc__)
    else:
        main('cuts', 64, channels, coverage, __doc__)
