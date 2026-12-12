// Versions of a book on the command line (#1960): --variant, --when and
// --var pick the version a run builds, and each command sets the output.
import { describe, expect, it } from 'bun:test';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { parseMarkdown, resolveConditionsConfig, type PostextConfig } from 'postext';
import { Options, UsageError } from '../args';
import { applyConditionOptions, withCommandOutput } from '../conditions';
import { commandOptions, findCommand } from '../commands';
import { loadBook } from '../input';
import type { Reporter } from '../log';

const reporter = { warn: () => {}, detail: () => {}, data: {} } as unknown as Reporter;
const CONFIG = {
  conditions: {
    axes: { audience: { values: ['student', 'teacher'] }, region: { values: ['eu', 'us'] } },
    variants: { 'teacher-us': { audience: 'teacher', region: 'us' } },
  },
  variables: { price: { $by: 'region', eu: '€24', us: '$26' } },
};

function book(): string {
  const dir = mkdtempSync(join(tmpdir(), 'postext-when-'));
  writeFileSync(join(dir, 'config.json'), JSON.stringify(CONFIG));
  writeFileSync(join(dir, 'notes.md'), '# Notes\n\n:::when{teacher}\nTip.\n:::\n\nPrice :var{price}.\n');
  return dir;
}
const texts = (config: PostextConfig, md: string) =>
  parseMarkdown(md, { conditions: resolveConditionsConfig(config.conditions, config.variables, config.locale) }).map((b) => b.spans.map((s) => s.text).join('')).filter((t) => t !== '');

describe('versions from the command line', () => {
  it('reads --variant, --when and --var', async () => {
    const dir = book();
    const base = { config: join(dir, 'config.json') };
    const plain = await loadBook([join(dir, 'notes.md')], new Options(base), reporter);
    expect(texts(plain.config, plain.chapters[0]!.markdown)).toEqual(['Notes', 'Price €24.']);
    const teacher = await loadBook([join(dir, 'notes.md')], new Options({ ...base, variant: 'teacher-us' }), reporter);
    expect(texts(teacher.config, teacher.chapters[0]!.markdown)).toEqual(['Notes', 'Tip.', 'Price $26.']);
    const when = await loadBook([join(dir, 'notes.md')], new Options({ ...base, variant: 'teacher-us', when: ['region=eu'], var: ['price=€20'] }), reporter);
    expect(texts(when.config, when.chapters[0]!.markdown)).toEqual(['Notes', 'Tip.', 'Price €20.']);
  });

  it('refuses a variant the book does not declare', () => {
    expect(() => applyConditionOptions(CONFIG as never, 'nope', [], [])).toThrow(UsageError);
  });

  it('sets the output of the command unless asked otherwise', () => {
    expect(withCommandOutput(CONFIG as never, 'epub').conditions?.output).toBe('epub');
    expect(withCommandOutput(applyConditionOptions(CONFIG as never, undefined, ['output=html'], []), 'pdf').conditions?.output).toBe('html');
    expect(withCommandOutput({}, 'pdf')).toEqual({});
  });

  it('--review-conditions keeps every version, marked (#1983)', () => {
    const reviewed = withCommandOutput(CONFIG as never, 'pdf', true);
    expect(reviewed.conditions?.review).toBe(true);
    expect(reviewed.conditions?.output).toBe('pdf');
    expect(withCommandOutput({}, 'pdf', true)).toEqual({});
    const md = '# Notes\n\n:::when{teacher}\nTip.\n:::\n';
    expect(texts(reviewed, md)).toEqual(['Notes', 'Tip.']);
    expect(texts(withCommandOutput(CONFIG as never, 'pdf'), md)).toEqual(['Notes']);
    const box = parseMarkdown(md, { conditions: resolveConditionsConfig(reviewed.conditions, undefined) }).find((b) => b.type === 'containerStart');
    expect(box?.containerAttrs?.title).toBe('audience: teacher');
    for (const name of ['pdf', 'html']) expect(commandOptions(findCommand(name)!).some((o) => o.name === 'review-conditions')).toBe(true);
  });
});
