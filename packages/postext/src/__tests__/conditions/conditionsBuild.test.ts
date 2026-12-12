// A whole build of a book with versions (#1960): the laid-out text, the
// running heads, the warnings and the teacher's edition follow the version.
import { describe, expect, it } from 'vitest';
import { buildDocument, collectConfigWarnings } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
import type { PostextConfig } from '../../types.js';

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

const config = (active: string | Record<string, string>, extra: Partial<PostextConfig> = {}): PostextConfig => ({
  conditions: {
    axes: { audience: { values: ['student', 'teacher'] }, region: { values: ['eu', 'us'] } },
    variants: { teacher: { audience: 'teacher' }, 'student-us': { audience: 'student', region: 'us' } },
    active,
  },
  variables: { product: 'Lantern', phone: { $by: 'region', eu: '900 123 456', us: '1-800-555-0100' } },
  ...extra,
});
const MD = [
  '# Lantern {#start}',
  '',
  'Welcome to :var{product}. Call :var{phone}.',
  '',
  ':::when{teacher}',
  '## Teaching notes {#notes}',
  '',
  'Start with the diagram before the definition.',
  ':::',
  '',
  'See :ref[notes] and :var{missing}.',
].join('\n');
const textOf = (doc: unknown): string => JSON.stringify(doc);

describe('a book with versions', () => {
  it('lays out the version asked for', () => {
    const teacher = buildDocument({ markdown: MD }, config('teacher'), createMeasurementCache());
    expect(textOf(teacher.pages)).toContain('diagram');
    expect(textOf(teacher.pages)).toContain('900');
    const student = buildDocument({ markdown: MD }, config('student-us'), createMeasurementCache());
    expect(textOf(student.pages)).not.toContain('diagram');
    expect(textOf(student.pages)).toContain('1-800');
  });

  it('warns of a reference into left-out content and of an unknown variable', () => {
    const doc = buildDocument({ markdown: MD }, config('student-us'), createMeasurementCache());
    const problems = (doc.contentWarnings ?? []).filter((w) => w.kind === 'condition').map((w) => (w as { problem: string; name?: string }).problem + ':' + (w as { name?: string }).name);
    expect(problems).toContain('refToExcluded:notes');
    expect(problems).toContain('variableUndefined:missing');
  });

  it('prints {var.name} in a running head', () => {
    const cfg = config('teacher', { header: { elements: [{ kind: 'text', id: 'run', content: '{var.product} guide', fontSize: { value: 9, unit: 'pt' }, placement: { anchor: { to: 'container', edge: 'top-left' } } }] } as unknown as PostextConfig['header'] });
    const doc = buildDocument({ markdown: `${MD}\n\n${'Line of text. '.repeat(400)}` }, cfg, createMeasurementCache());
    expect(textOf(doc.pages)).toContain('Lantern guide');
  });

  it('checks the config', () => {
    const warnings = collectConfigWarnings({ ...config('nope'), variables: { x: { $by: 'size', a: '1' } }, header: { elements: [{ kind: 'text', id: 'run', content: '{var.y}', placement: { anchor: { to: 'container', edge: 'top-left' } } }] } } as unknown as PostextConfig);
    expect(warnings.map((w) => `${w.path}=${w.value}`)).toEqual(expect.arrayContaining(['conditions.active=nope', 'variables.x.$by=size', 'variables=y']));
  });
});
