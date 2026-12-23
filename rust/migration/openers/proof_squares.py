"""Reference cases for statement squares in ordinary and tagged mathematics."""
import json
import sys


def inputs():
    for em, measure in [(10, 342), (13.5, 152.5), (24, 456)]:
        for command in [r'\square', r'\blacksquare']:
            for tex, display in [(command, False), (command, True), ('a+' + command, False),
                                 ('a+1\\tag*{$' + command + '$}', True)]:
                yield dict(tex=tex, display=display, em=em, containerWidthPx=measure, lineBoxPx=1.2*em)
        for tag in ['', r'\tag{3}']:
            yield dict(tex='a+1' + tag, display=True, em=em, containerWidthPx=measure, lineBoxPx=1.2*em)


if __name__ == '__main__':
    for i in range(1 if '--smoke' in sys.argv else 106):
        for row in inputs():
            print(json.dumps(row))
