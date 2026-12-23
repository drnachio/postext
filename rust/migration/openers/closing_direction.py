"""Check proof endings in both base directions, including lines with reordered runs."""
from closing import channels, coverage
from statement_pages import main

if __name__ == '__main__':
    main('closing', 64, channels, coverage, __doc__)
