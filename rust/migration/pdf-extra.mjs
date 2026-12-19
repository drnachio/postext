// Independent inputs for typed forms, link boundaries and outline behavior.
// The ordinary archival matrix remains untouched.
const link = (t) => '[' + t + '](https://example.org)';
const field = (name, value, attrs = '') =>
  ':chip[' + value + ']{style="field" field="' + name + '" ' + attrs + '}';
const amount = (f, t) => field('price.' + f, t, 'format="' + f + '"');
const repeated = field('entry', 'Ana', 'tooltip="Your name" required="true"');
const numbers = ['currency', 'integer', 'decimal', 'percent']
  .map((f, i) => f + ' ' + amount(f, ['-1234.5','2.5','1.235,03','40'][i])).join('\n\n');
const formulas = [
  field('a','1','kind="number"'), field('b','2','format="decimal"'),
  field('quantity',' ','calc="sum(a, b)"'),
  field('amount',' ','calc="product(quantity, 2.5)" format="currency"'),
  field('total',' ','calc="avg(a, product(2, b), amount)"'),
].join('\n\n');
const controls = [
  field('box',' ','kind="checkbox" on="1" tooltip="Accept"'),
  field('city','Paris','kind="choice" options="Paris | Rome | Seoul"'),
  field('memo','café','multiline="true" readonly="true"'),
].join('\n\n');
export const extra = [
  ['ua1', {}, repeated + ' and ' + repeated + '.'],
  ['4 ua2', {}, controls],
  ['2u ua1', {}, formulas],
  ['', {}, formulas],
  ['ua1', {}, numbers],
  ['', {forms:{separatorStyle:2, currencyBefore:false, currency:'EUR'}}, numbers],
  ['2u', {accessible:false}, controls],
  ['ua2', {}, '# Book\n\n### Part one\n\n## Part two\n\n## Part three\n\n# Appendix'],
  ['ua1', {}, [
    'See ' + link('site') + '.',
    link('site') + ', and ' + link('site') + '!',
    '(' + link('brackets') + ') ' + link('word') + 's',
    'before' + link('word') + ', end',
    link('a word') + ' ' + link('b'),
    '[a](https://a.com)[b](https://b.com)',
  ].join('\n\n')],
  ['3a', {}, '### Title\n\nText with **bold and *mixed* type**, a link to ' + link('a site') + ' and a soft hyphen: inter\u00adnational.'],
  ['2u', {}, 'One ' + field('key','word') + '\n\n' + field('x','1234.5','format="decimal"')],
  ['ua1', {}, '## Ledger\n\n'+field('list.a','A')+' '+field('list.b','B')+' '+field('other','C')],
  ['4 ua2',{},'# Table\n\n| A | B |\n|---|---|\n| 12 | 42 |\n| 34 | 9 |'],
  ['2u ua1',{},'# Example\n\nA simple note.[^1]\n\n[^1]: The note.'],
];
