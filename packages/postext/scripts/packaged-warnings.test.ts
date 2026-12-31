import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { formatWarning } from '../dist/index.js';

const samples = (name: string) => JSON.parse(readFileSync(
  new URL(`../../../rust/migration/findings/${name}.json`, import.meta.url), 'utf8',
));

it('explains the ten formerly unworded findings just like native Rust', () => {
  const spoken: Record<string, string> = samples('native-wording');
  const actual: Record<string, string> = {};
  for (const { finding, text } of samples('wording')) {
    if (!Object.hasOwn(spoken, finding.kind)) continue;
    expect(text).toContain(`Warning "${finding.kind}"`);
    actual[finding.kind] = formatWarning(finding);
  }
  expect(actual).toEqual(spoken);
});

it('distinguishes reason codes, valid units and corrections to spelling', () => {
  const unknown = { kind: 'unknownConfigValue' as const, used: '' };
  expect(formatWarning({ ...unknown, path: 'conditions.active', value: 'techer', suggestion: 'teacher' }))
    .toBe('conditions.active: "techer" cannot be used here (did you mean "teacher"?)');
  expect(formatWarning({ ...unknown, path: 'production.versions[0].isbn', value: 'badText' }))
    .toBe('production.versions[0].isbn: has a value of the wrong kind — left out');
  const unit = 'header.elements[0].placement.size.width.unit';
  expect(formatWarning({ ...unknown, path: unit, value: '%', used: '0px' }))
    .toBe(`${unit}: unknown unit "%" — 0px applies. Use px, pt, mm, cm, in, em or rem`);
  const pdf = { kind: 'pdfConformanceConflict' as const, path: 'pdfGeneration.conformance' };
  expect(formatWarning({ ...pdf, value: 'pdfa-4', used: 'pdfua-1', suggestion: 'pdfA4WithUa1' }))
    .toBe(`${pdf.path}: pdfa-4 is PDF 2.0 and PDF/UA-1 is not — pdfua-1 is kept and pdfa-4 is left out`);
  expect(formatWarning({ ...pdf, value: 'plan.xlsx', used: '', suggestion: 'attachNotAllowed' }))
    .toBe(`${pdf.path}: this PDF/A part takes no attachments — plan.xlsx not attached`);
});
