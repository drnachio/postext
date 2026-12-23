"""Surround proof squares with real Nemeth, label and expression boundaries."""
import json


def contexts():
    for name in ['square', 'blacksquare']:
        cmd = '\\' + name
        for before, after in [
            ('', ''), ('a', ' b'), ('(', ')'), ('[', ']'), ('1', '2'),
            ('+', '+'), ('a=', '=a'), ('a,', ',b'), ('a', '+2'), ('a+', ' =1'),
            ('', r'\blacksquare'), (r'\square', ' a'), ('a', '(b)'), ('(a)', ' b'),
            ('', '^2'), ('x^{', '}'), ('x_{', '}'), (r'\sqrt{', '}'),
            (r'\frac{', '}{a}'), (r'\frac{a}{', '}'), ('a', '-1'), ('a', ':'),
            ('=', ''), ('', r'\le 2'), (r'\text{open}', ''), (r'\sin', ' a'),
            ('', r'\times a'), ('x^2', ' x'), ('', ' =1'), ('a', ' =b'),
        ]:
            yield before + cmd + after, False
        for spec in [r'\tag*{$@$}', r'\tag{$@$}', r'\tag*{$ @ $}', r'\tag*{A $@$}']:
            yield 'a+1' + spec.replace('@', cmd), True
    yield r'\Box', False
    yield r'1+\Box', False


if __name__ == '__main__':
    for tex, display in contexts():
        print(json.dumps(dict(tex=tex, display=display, occurrences=1)))
