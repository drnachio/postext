import { describe, expect, it } from 'vitest';
import type { PostextConfig } from 'postext';
import { baseConfig, layOut } from '../__tests__/vdt.js';
import { bookStylesheet, type CssRule } from '../css.js';

// #2245: a near-white heading colour meant for a dropped print decoration tab
// must fall back to a legible dark ink on bare reflowable pages and part
// dividers, while keeping its light ink inside dark-background callouts.

const hex = (h: string) => ({ hex: h, model: 'hex' as const });

const rulesOf = (config: PostextConfig, composedFrameStyles: string[] = []): CssRule[] =>
  bookStylesheet(
    layOut('# Heading\n\nBody.', { ...baseConfig, ...config }).config,
    '',
    { vertical: false, ...(composedFrameStyles.length > 0 ? { composed: { frameStyles: composedFrameStyles } } : {}) },
  ).rules;

const decls = (rules: CssRule[], selector: string): readonly string[] =>
  rules.find((r) => r.selector === selector)?.decls ?? [];

describe('near-white heading contrast guard in reflowable EPUB (#2245)', () => {
  it('falls back to dark ink for bare h1 and restores white inside dark callout frames', () => {
    const rules = rulesOf(
      {
        bodyText: { color: hex('#1d2f3f') },
        headings: {
          color: hex('#1d2f3f'),
          levels: [{ level: 1, color: hex('#ffffff') }],
        },
        calloutStyles: [
          { id: 'titulo', backgroundEnabled: false },
          { id: 'portada', backgroundEnabled: true, background: hex('#1b6aa0') },
          { id: 'dato', backgroundEnabled: true, background: hex('#e1f0fa') },
        ],
      },
      ['titulo', 'portada', 'dato'],
    );

    expect(decls(rules, 'h1')).toContain('color: #1d2f3f');
    expect(decls(rules, 'aside.pt-callout-portada h1, div.pt-frame.pt-callout-portada h1')).toContain('color: #ffffff');
    expect(rules.some((r) => r.selector.includes('pt-callout-dato h1'))).toBe(false);
    expect(rules.some((r) => r.selector.includes('pt-callout-titulo h1'))).toBe(false);
  });
});
