// A plain review (#1985): every version's text kept, unmarked, with the
// ranges each condition holds, for a writer that marks them itself (the
// IDML export's conditional text).
import { describe, expect, it } from 'vitest';
import { applyConditions, resolveConditionsConfig } from '../../index.js';
import type { ConditionsConfig } from '../../types.js';

const CONDITIONS: ConditionsConfig = {
  axes: { audience: { values: ['student', 'teacher'] }, region: { values: ['eu', 'us'] } },
  active: { audience: 'student', region: 'eu' },
  review: 'plain',
};
const MD = [
  'Call :when[900 123 456]{region=eu}:when[1-800-555-0100]{region=us} now.',
  '',
  ':::when{audience=teacher}',
  'Start with the diagram.',
  ':::',
  ':::otherwise',
  'Try the exercise.',
  ':::',
  '',
  ':::when{output=screen}',
  'Only on screen.',
  ':::',
  '',
  '## Answers {when="audience=teacher"}',
  '',
  'The answer is :var{answer}.',
  '',
  '## After',
  '',
  'Everyone reads this.',
].join('\n');

const ctx = resolveConditionsConfig(CONDITIONS, { answer: '42' });
const result = applyConditions(MD, ctx)!;
const rangeOf = (text: string) => {
  const at = MD.indexOf(text);
  return result.conditional!.filter((r) => r.start <= at && r.end >= at + text.length).sort((a, b) => b.when.length - a.when.length)[0];
};

describe('a plain review', () => {
  it('keeps every version and drops what only the output leaves out', () => {
    expect(result.text).toContain('900 123 456');
    expect(result.text).toContain('1-800-555-0100');
    expect(result.text).toContain('Start with the diagram.');
    expect(result.text).toContain('Try the exercise.');
    expect(result.text).toContain('## Answers');
    expect(result.text).not.toContain('Only on screen.');
    expect(result.text).not.toMatch(/:::|:chip|:mark/);
  });

  it('says what each conditional range holds under', () => {
    expect(rangeOf('900 123 456')!.when.map((t) => t.source)).toEqual(['region=eu']);
    expect(rangeOf('1-800-555-0100')!.when.map((t) => t.source)).toEqual(['region=us']);
    expect(rangeOf('Start with the diagram.')!.when.map((t) => t.source)).toEqual(['audience=teacher']);
    expect(rangeOf('Try the exercise.')!.when.map((t) => t.source)).toEqual(['not (audience=teacher)']);
    // A heading's condition holds its section, up to the next heading.
    expect(rangeOf('## Answers')!.when.map((t) => t.source)).toEqual(['audience=teacher']);
    expect(rangeOf('The answer is')!.when.map((t) => t.source)).toEqual(['audience=teacher']);
    expect(rangeOf('Everyone reads this.')).toBeUndefined();
    expect(rangeOf('## After')).toBeUndefined();
  });

  it('says where the variables are printed', () => {
    const at = MD.indexOf(':var{answer}');
    expect(result.variableUses).toEqual([{ start: at, end: at + ':var{answer}'.length, name: 'answer' }]);
    expect(result.text).toContain('The answer is 42.');
  });

  it('reads as before without it', () => {
    const active = applyConditions(MD, resolveConditionsConfig({ ...CONDITIONS, review: false }, { answer: '42' }))!;
    expect(active.conditional).toBeUndefined();
    expect(active.text).not.toContain('Start with the diagram.');
  });
});
