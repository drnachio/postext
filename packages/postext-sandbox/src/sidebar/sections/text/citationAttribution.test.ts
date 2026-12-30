import { expect, it } from 'vitest';
import { DEFAULT_LABELS } from '../../../types/defaultLabels.js';
import { citationAttribution } from './citationAttribution.js';

it('credits the installed processor and keeps the style licence', () => {
  const label = DEFAULT_LABELS.citationsAttribution;
  expect(citationAttribution(label, true)).toBe(
    'Citations are formatted with Postext and the styles of the Citation Style Language project (CC BY-SA 3.0).',
  );
  expect(citationAttribution(label, false)).toBe(label);
  const custom = 'Hosted with a custom processor. CSL styles under CC BY-SA 3.0.';
  expect(citationAttribution(custom, true)).toBe(custom);
});

it.each([
  ['citeproc-js (Frank Bennett، CPAL 1.0) وأنماط CSL', 'Postext وأنماط CSL'],
  ['citeproc-js（Frank Bennett、CPAL 1.0）とCSL', 'PostextとCSL'],
  ['citeproc-js（Frank Bennett，CPAL 1.0）和CSL', 'Postext和CSL'],
])('preserves local punctuation outside the credit in %s', (label, expected) => {
  expect(citationAttribution(label, true)).toBe(expected);
});
