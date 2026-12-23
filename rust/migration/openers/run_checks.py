"""Check source preservation, independent edits and statement rejections."""
from collections import Counter

from box_checks import CATALOG, main


def verify(expected, row):
    edits = row.get('edits', [])
    label = expected['status']
    change = label in ('body', 'title', 'changed-since-export') or label.endswith('-body')
    if (row.get('markdown') != expected['after'] or row.get('fields') != CATALOG or
            row.get('changed') != change):
        return False
    applied = [e for e in edits if e['status'] == 'applied']
    blocked = [e for e in edits if e['status'] != 'applied']
    if bool(applied) != change or any(e.get('resourceId') or e.get('chapter') != 'body.md' for e in applied):
        return False
    if label == 'changed-since-export':
        return bool(blocked) and all(e['status'] == 'conflict' and e.get('reason') == label for e in blocked)
    if label.startswith('reported'):
        # A detached target has no source or chapter to own an edit.
        # The Rust reader reports a diagnostic, the compatibility API
        # reports a rejection at the unmapped position.
        if not blocked:
            return row.get('diagnostics') == ['docxGeneratedReview']
        return all(e['status'] == 'rejected' and e.get('reason') == 'generated' and
                   e['start'] == e['end'] == -1 for e in blocked)
    if label.startswith('generated'):
        return bool(blocked) and all(e['status'] == 'rejected' and e.get('reason') == 'generated' for e in blocked)
    return not blocked


def summarize(wanted, data):
    counts = Counter()
    for key, row in data.items():
        expected = wanted[key]
        if 'error' in row:
            counts['unreadable'] += 1
        elif expected['after'] != row.get('markdown'):
            counts['unexpected'] += 1
            if expected['status'] == 'generated' and row.get('changed'):
                counts['changedByLabel'] += 1
            try:
                row['markdown'].encode()
            except UnicodeEncodeError:
                counts['splitSurrogate'] += 1
        else:
            counts['exact'] += 1
    print('sources', dict(counts))
    return dict(counts)


if __name__ == '__main__':
    main(__doc__, verify=verify, summarize=summarize)
