// Review every version at once (#1983): `conditions.review` keeps the text
// each version leaves out, marked in its axis's colour with a label.
import { describe, expect, it } from 'vitest';
import { applyConditions, buildDocument, resolveConditionsConfig, reviewLegend, reviewStyleId } from '../../index.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { createMeasurementCache } from '../../measure/index.js';
import type { ConditionsConfig, PostextConfig } from '../../types.js';

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const CONDITIONS: ConditionsConfig = {
  axes: {
    audience: { values: ['student', 'teacher'], labels: { teacher: "Teacher's edition" }, color: '#c0392b' },
    region: { values: ['eu', 'us'] },
  },
  active: { audience: 'student', region: 'eu' },
};
const MD = [
  '# Lantern',
  '',
  'Call :when[900 123 456]{region=eu}:when[1-800-555-0100]{region=us} for help.',
  '',
  ':::when{audience=teacher}',
  'Start with the diagram before the definition.',
  ':::',
  ':::otherwise',
  'Try the exercise before you read on.',
  ':::',
  '',
  '## Answers {when="audience=teacher"}',
  '',
  'The answers to every exercise.',
  '',
  '## Next steps',
  '',
  'Closing text.',
].join('\n');

const context = (review: boolean) => resolveConditionsConfig({ ...CONDITIONS, ...(review ? { review } : {}) }, undefined);

describe('a review of every version', () => {
  it('keeps every branch, boxed and labelled, where a build keeps one', () => {
    const plain = applyConditions(MD, context(false))!;
    expect(plain.text).not.toContain('diagram');
    expect(plain.text).not.toContain('1-800');
    const review = applyConditions(MD, context(true))!;
    expect(review.excluded).toEqual([]);
    for (const text of ['diagram', 'Try the exercise', '900 123 456', '1-800-555-0100', 'The answers']) expect(review.text).toContain(text);
    // A block: a box with its axis's style and the condition as its title.
    expect(review.text).toContain(`:::callout{type="${reviewStyleId('audience', false)}" title="audience: Teacher's edition"}`);
    expect(review.text).toContain(`:::callout{type="${reviewStyleId('audience', true)}" title="not audience: Teacher's edition"}`);
    // A phrase: a label chip and a band, struck when this version leaves it out.
    expect(review.text).toContain(`:chip[region: eu]{style="${reviewStyleId('region', true)}-label"}\u00a0:mark[900 123 456]{style="${reviewStyleId('region', true)}"}`);
    expect(review.text).toContain(`:mark[1-800-555-0100]{style="${reviewStyleId('region', false)}"}`);
    // A heading's section is boxed up to the next heading of its level.
    const answers = review.text.indexOf('## Answers');
    const next = review.text.indexOf('## Next steps');
    expect(review.text.slice(0, answers)).toMatch(/:::callout\{type="postext-review-axis-audience-out"[^\n]*\}\n$/);
    expect(review.text.slice(answers, next)).toMatch(/\n:::\n$/);
  });

  it('keeps the active version only inside an exercise', () => {
    const md = [':::exercise{type="open"}', 'Explain.', ':::when{teacher}', 'Model answer.', ':::', ':::'].join('\n');
    const out = applyConditions(md, context(true))!;
    expect(out.text).not.toContain('Model answer');
    expect(out.text).not.toContain('callout');
  });

  it('keys the parse on the review and adds its styles after the book’s', () => {
    expect(context(true).key).not.toBe(context(false).key);
    const resolved = resolveAllConfig({ conditions: { ...CONDITIONS, review: true } });
    expect(resolved.calloutStyles[0]!.id).toBe('note');
    const box = resolved.calloutStyles.find((s) => s.id === reviewStyleId('audience', true));
    expect(box?.stripe.enabled).toBe(true);
    expect(box?.stripe.color.hex).toBe('#c0392b');
    expect(resolved.markStyles.some((s) => s.id === reviewStyleId('region', false) && s.line?.position === 'through')).toBe(true);
    expect(resolveAllConfig({ conditions: CONDITIONS }).markStyles.some((s) => s.id.startsWith('postext-review-'))).toBe(false);
  });

  it('lays every version out, its marks painted in the axis colours, with no warning of its own styles', () => {
    const config: PostextConfig = { conditions: { ...CONDITIONS, review: true } };
    const doc = buildDocument({ markdown: MD }, config, createMeasurementCache());
    const text = JSON.stringify(doc.pages);
    for (const t of ['diagram', 'Try the exercise', '1-800-555-0100', 'The answers']) expect(text).toContain(t);
    expect(text).toContain(`"styleId":"${reviewStyleId('audience', false)}"`);
    expect(text).toMatch(/"highlights":\[\{[^\]]*"color":"#[0-9a-f]{6}"/);
    expect((doc.contentWarnings ?? []).filter((w) => /unknown(Mark|Chip)Style|unknownCalloutType|condition/.test(w.kind))).toEqual([]);
    const student = buildDocument({ markdown: MD }, { conditions: CONDITIONS }, createMeasurementCache());
    expect(JSON.stringify(student.pages)).not.toContain('diagram');
  });

  it('gives a legend of the axes and their colours', () => {
    const legend = reviewLegend(CONDITIONS.axes!);
    expect(legend.map((e) => [e.axis, e.color])).toEqual([['audience', '#c0392b'], ['region', expect.stringMatching(/^#[0-9a-f]{6}$/)]]);
    expect(legend[0]!.values).toEqual([{ value: 'student', label: 'student' }, { value: 'teacher', label: "Teacher's edition" }]);
  });
});
