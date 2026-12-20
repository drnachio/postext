import { describe, expect, it } from 'vitest';
import { applyConditions, type ConditionContext } from '../../conditions/apply.js';
import { evaluateCondition, parseCondition } from '../../conditions/expression.js';
import { resolveConditionsConfig } from '../../defaults/structure/conditions.js';
import { parseMarkdown } from '../../parse/blockParser.js';
import type { ConditionsConfig, VariablesConfig } from '../../types/structure/conditions.js';

const AXES: ConditionsConfig['axes'] = {
  audience: { values: ['student', 'teacher'] },
  region: { values: ['eu', 'us', 'latam'], default: 'eu' },
};
const VARS: VariablesConfig = { product: 'Lantern', price: { $by: 'region', eu: '€24', us: '$26' } };

function ctxOf(active: ConditionsConfig['active'], output?: ConditionsConfig['output']) {
  return resolveConditionsConfig({ axes: AXES, variants: { 'teacher-us': { audience: 'teacher', region: 'us' } }, active, output }, VARS, 'en');
}
const plain = (ctx: ConditionContext, md: string): string => applyConditions(md, ctx)?.text ?? md;
const texts = (md: string, active: ConditionsConfig['active'], output?: ConditionsConfig['output']) =>
  parseMarkdown(md, { conditions: ctxOf(active, output) }).map((b) => b.spans.map((s) => s.text).join('')).filter((t) => t !== '');

describe('condition expressions', () => {
  const scope = { axes: { audience: { values: ['student', 'teacher'] }, region: { values: ['eu', 'us'] } }, values: { audience: 'teacher', region: 'eu', output: 'html' } };
  const holds = (s: string) => evaluateCondition(parseCondition(s), scope);
  it('reads values, lists, negation, and/or and bare values', () => {
    expect(holds('audience=teacher')).toBe(true);
    expect(holds('audience=student')).toBe(false);
    expect(holds('region="us eu"')).toBe(true);
    expect(holds('region=us,latam')).toBe(false);
    expect(holds('region!=us')).toBe(true);
    expect(holds('teacher')).toBe(true);
    expect(holds('not teacher')).toBe(false);
    expect(holds('!teacher')).toBe(false);
    expect(holds('audience=teacher region=us')).toBe(false);
    expect(holds('audience=teacher or region=us')).toBe(true);
    expect(holds('(student or teacher) and not region=us')).toBe(true);
    expect(holds('output=screen')).toBe(true);
    expect(holds('print')).toBe(false);
    expect(holds('')).toBe(true);
  });
  it('reports axes and values nothing declares', () => {
    const seen: unknown[] = [];
    evaluateCondition(parseCondition('product=pro audience=parent'), scope, (p) => seen.push(p));
    expect(seen).toEqual([{ problem: 'unknownAxis', axis: 'product' }, { problem: 'unknownValue', axis: 'audience', value: 'parent' }]);
  });
});

describe('conditional Markdown', () => {
  const md = [
    'Intro.',
    '',
    ':::when{audience=teacher}',
    'Teaching tip.',
    ':::',
    ':::otherwise',
    'Try it yourself.',
    ':::',
    '',
    'Call :when[900 123 456]{region=eu}:when[1-800-555]{region=us} for :var{product}, :var{price}.',
  ].join('\n');

  it('keeps one branch and one phrase, and prints the variables', () => {
    expect(texts(md, { audience: 'teacher' })).toEqual(['Intro.', 'Teaching tip.', 'Call 900 123 456 for Lantern, €24.']);
    expect(texts(md, 'teacher-us')).toEqual(['Intro.', 'Teaching tip.', 'Call 1-800-555 for Lantern, $26.']);
    expect(texts(md, undefined)).toEqual(['Intro.', 'Try it yourself.', 'Call 900 123 456 for Lantern, €24.']);
  });

  it('keeps code line pointers in the original chapter after edition selection', () => {
    const source = md + '\n\n```js\nlet row = 1;\ndraw(row);\n```\n';
    const blocks = parseMarkdown(source, { conditions: ctxOf({ audience: 'teacher' }) });
    const listing = blocks.find((b) => b.type === 'code')!;
    expect(listing.code!.lineStarts).toEqual([source.indexOf('let row'), source.indexOf('draw(row)')]);
  });

  it('maps every source offset back to the Markdown as written', () => {
    const blocks = parseMarkdown(md, { conditions: ctxOf({ audience: 'teacher' }) });
    const tip = blocks[1]!;
    expect(md.slice(tip.sourceStart, tip.sourceEnd)).toBe('Teaching tip.');
    const call = blocks[2]!;
    expect(md.slice(call.sourceStart, call.sourceStart + 5)).toBe('Call ');
    expect(md.slice(call.sourceEnd - 1, call.sourceEnd)).toBe('.');
  });

  it('leaves out a fence, a heading section and a directive line by `when`', () => {
    const doc = [
      '# One',
      '',
      ':::callout{type="note" when="teacher"}',
      'Note.',
      ':::',
      '',
      '## Answers {when="audience=teacher"}',
      '',
      'The answers.',
      '',
      '### Detail',
      '',
      'More answers.',
      '',
      '## Next',
      '',
      'Body.',
    ].join('\n');
    expect(texts(doc, { audience: 'student' })).toEqual(['One', 'Next', 'Body.']);
    expect(texts(doc, { audience: 'teacher' })).toEqual(['One', 'Note.', 'Answers', 'The answers.', 'Detail', 'More answers.', 'Next', 'Body.']);
  });

  it('reads `:::otherwise{…}` as an else-if and nests in containers', () => {
    const doc = [':::callout', ':::when{region=us}', 'US.', ':::', ':::otherwise{region=latam}', 'LatAm.', ':::', ':::otherwise', 'EU.', ':::', ':::'].join('\n');
    expect(texts(doc, { region: 'latam' })).toEqual(['LatAm.']);
    expect(texts(doc, { region: 'eu' })).toEqual(['EU.']);
  });

  it('follows the output and leaves code alone', () => {
    const doc = ':::when{print}\nScan the code.\n:::\n:::when{screen}\nWatch the film.\n:::\n\n```md\n:var{product}\n```';
    expect(texts(doc, undefined, 'pdf')[0]).toBe('Scan the code.');
    expect(texts(doc, undefined, 'html')[0]).toBe('Watch the film.');
    expect(plain(ctxOf(undefined), doc)).toContain(':var{product}');
  });

  it('reports what it cannot read', () => {
    const doc = ':::when{product=pro}\nx\n:::\n:::otherwise\ny\n:::\n\nText.\n\n:::otherwise\nz\n:::\n\nAsk :var{phone}.\n\n:::when{audience=student region=us}\nw\n:::';
    const r = applyConditions(doc, resolveConditionsConfig({ axes: AXES, variants: { a: { audience: 'teacher' }, b: { audience: 'student', region: 'eu' } } }, VARS))!;
    expect(r.issues.map((i) => i.problem)).toEqual(['unknownAxis', 'neverShown', 'strayOtherwise', 'neverShown', 'variableUndefined']);
    expect(r.text).toContain('[phone]');
  });

  it('reads a text without marks as before', () => {
    expect(applyConditions('Plain text.', ctxOf(undefined))).toBeUndefined();
  });
});

describe('resolveConditionsConfig', () => {
  it('fills defaults, a variant, the output and the variables', () => {
    const r = ctxOf('teacher-us', 'epub');
    expect(r.values).toMatchObject({ audience: 'teacher', region: 'us', output: 'epub', locale: 'en' });
    expect(r.variant).toBe('teacher-us');
    expect(r.variables).toEqual({ product: 'Lantern', price: '$26' });
    const latam = ctxOf({ region: 'latam' });
    expect(latam.variablesWithoutValue).toEqual(['price']);
    expect(ctxOf('nope').unknownVariant).toBe('nope');
  });
});

const SCOPE = { axes: { audience: { values: ['student', 'teacher'] }, region: { values: ['eu', 'us'] } }, values: { audience: 'student', region: 'eu' } };
describe('condition scanner', () => {
  it('reads long runs of quotes and operators in linear time', () => {
    const started = Date.now();
    for (const text of ['"'.repeat(50000), 'a='.repeat(25000), "'x".repeat(25000), '!('.repeat(25000)]) {
      evaluateCondition(parseCondition(text), SCOPE);
    }
    expect(Date.now() - started).toBeLessThan(2000);
  });

  it('reads spaced operators and quoted values', () => {
    expect(evaluateCondition(parseCondition('audience = student'), SCOPE)).toBe(true);
    expect(evaluateCondition(parseCondition('region="us eu" and !teacher'), SCOPE)).toBe(true);
    expect(evaluateCondition(parseCondition('audience != student or (region = us)'), SCOPE)).toBe(false);
  });
});
