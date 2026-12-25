// Texts with conditions and what 1.x makes of them in a review of every
// version. Run from the repository root:
//   bun rust/migration/review/cases.ts > rust/migration/review/cases.json
import { applyConditions, conditionWarnings, resolveConditionsConfig } from '../../../packages/postext/src/index.ts';
import { reviewStyles } from '../../../packages/postext/src/conditions/review.ts';

const axes = {
  audience: { values: ['student', 'teacher'], label: 'Audience', labels: { teacher: 'Teacher\'s "own" [edition]' }, color: '#c0392b' },
  region: { values: ['eu', 'us', 'latam'], default: 'us', labels: { eu: 'Europe' } },
  'print run': { values: ['first', 'second'] },
};
const variables = { price: { $by: 'region', eu: '10 €', us: '$11' }, name: 'Ada', pages: { $by: 'audience', student: '90' } };

// A small generator with a fixed seed, so that the file can be made again.
let seed = 20261225;
const next = (n: number) => {
  seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
  return (seed >>> 8) % n;
};
const pick = <T,>(list: readonly T[]): T => list[next(list.length)]!;
const TESTS = ['audience=teacher', 'audience=student', 'region=eu', 'region!=us', 'region="eu latam"', 'teacher', 'output=html', 'not teacher', 'teacher and region=us', '(eu or us) and student', 'locale=en', 'unknown=1', 'eu', 'print', '', 'region="eu mars"', 'nonsense', 'output!=paper'];
const PHRASES = [':::otherwise\nstray\n:::', ':var{pages} and :var{ pages }', 'plain words', 'a :when[phrase]{region=eu} here', 'x :when[one :when[two]{us} three]{teacher} y', ':var{price} and :var{missing}', '`:when[code]{eu}`', 'ñandú 😀 :when[ñ😀]{student} z', '\\:when[a]{eu}', ':when[a \\] b]{audience!=teacher}.', '- item :when[in list]{eu}', 'over :when[two\nlines]{us} and :var{name}\nor\n:when[three\n\nlines]{eu}', 'open `code :when[a]{us}\nshut` :when[b]{us}', 'text {#one} and :when[here {#two}]{region=eu}', 'see :ref{id="one"}, :ref[two] and @fig:three', '[link](#two) with a note[^n] :ref{#one}', '[^n]: The note.', '\\ref{fig:three} :when[![](a.png){#fig:three}]{teacher and region=eu}'];
const quote = (t: string) => (t.includes('"') ? `'${t}'` : `"${t}"`);

function blocks(depth: number, inside: number): string[] {
  const out: string[] = [];
  for (let n = 1 + next(4); n > 0; n--) {
    const kind = next(depth > 2 ? 4 : 11);
    const mark = ':'.repeat(3 + (next(5) === 0 ? 1 : 0));
    if (kind < 3) out.push(pick(PHRASES), '');
    else if (kind === 3) out.push(`${'#'.repeat(1 + next(3))} Heading ${next(90)}${next(2) ? ` {when=${quote(pick(TESTS))}}` : ''}`, '');
    else if (kind < 7) {
      out.push(`${mark}when{${pick(TESTS)}}`, ...blocks(depth + 1, inside), mark);
      for (let k = next(3); k > 0; k--) out.push(`:::otherwise${next(2) ? `{${pick(TESTS)}}` : ''}`, ...blocks(depth + 1, inside), ':::');
      out.push('');
    } else if (kind === 7) out.push(`${mark}callout{type="note"${next(2) ? ` when=${quote(pick(TESTS))}` : ''}}`, ...blocks(depth + 1, inside), mark, '');
    else if (kind === 8) out.push(`${mark}exercise{type="open"${next(3) ? '' : ` when=${quote(pick(TESTS))}`}}`, ...blocks(depth + 1, 1), mark, '');
    else if (kind === 9) out.push(`::resource{id="a" when=${quote(pick(TESTS))}}`, '');
    else out.push('```', ':::when{eu}', 'code', ':::', '```', `:::pagebreak{when=${quote(pick(TESTS))}}`, '');
  }
  return out;
}

const variants = { first: { audience: 'student' }, second: { audience: 'teacher', region: 'us' } };
const actives = [{ audience: 'student', region: 'eu' }, { audience: 'teacher', region: 'us' }, {}];
const usual = (text: string, active: object) => applyConditions(text, resolveConditionsConfig({ axes, active }, variables))!.text;
// Every version's text without marks, and where each condition holds.
const plain = (text: string, active: object) => {
  const made = applyConditions(text, resolveConditionsConfig({ axes, active, review: 'plain' }, variables))!;
  return {
    text: made.text,
    parts: made.conditional!.map((c) => [c.start, c.end, c.when.map((t) => t.source)]),
    variables: made.variableUses.map((v) => [v.start, v.end, v.name]),
  };
};
const warnings = (text: string, conditions: object) =>
  conditionWarnings(text, resolveConditionsConfig({ axes, variants, ...conditions }, variables)).map(({ kind, ...w }) => w);
const cases = [];
for (let i = 0; i < 400; i++) {
  const text = blocks(0, 0).join('\n') + (next(3) ? '\n' : '');
  const conditions = { axes, active: pick(actives), review: true as const };
  const ctx = resolveConditionsConfig(conditions, variables);
  const made = applyConditions(text, ctx);
  if (made && text.length < 700 && cases.length < 160) cases.push({ text, active: conditions.active, review: made.text, usual: usual(text, conditions.active), plain: plain(text, conditions.active), warnings: { review: warnings(text, conditions), usual: warnings(text, { active: conditions.active }) } });
}
const { markStyles, chipStyles, calloutStyles } = reviewStyles(axes);
console.log(JSON.stringify({ axes, variants, variables, styles: { markStyles, chipStyles, calloutStyles }, cases }));
