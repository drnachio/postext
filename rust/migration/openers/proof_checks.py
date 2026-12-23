"""Check source preservation, effective emphasis and proof sign ownership."""
from box_checks import CATALOG, main
from run_checks import verify as statement, summarize


def verify(expected, row):
    if expected['status'] != 'absent':
        return statement(expected, row)
    return (row.get('markdown') == expected['after'] and row.get('fields') == CATALOG
            and row.get('changed') is False and all(
                e['status'] == 'conflict' and e.get('reason') == 'target-missing'
                for e in row.get('edits', [])))


if __name__ == '__main__':
    main(__doc__, verify=verify, summarize=summarize)
