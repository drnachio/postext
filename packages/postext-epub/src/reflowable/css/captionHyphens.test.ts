import { describe, expect, it } from 'vitest';
import type { PostextConfig } from 'postext';
import { baseConfig, layOut } from '../__tests__/vdt.js';
import { bookStylesheet, type CssRule } from '../css.js';

// `hyphenation` and `lineHeight` of captions, notes and tables (#1528) in
// the reflowable stylesheet: hyphens as the body's when on, the leading as
// a ratio of the text's own size.

const rulesOf = (config: PostextConfig, vertical = false): CssRule[] => bookStylesheet(layOut('Text.', { ...baseConfig, ...config }).config, '', { vertical }).rules;
const decls = (rules: CssRule[], selector: string): readonly string[] => rules.find((r) => r.selector === selector)?.decls ?? [];

describe('captions, notes and tables in the reflowable stylesheet', () => {
  it('keeps their hyphens manual and their leading the body by default', () => {
    const rules = rulesOf({});
    expect(decls(rules, 'figcaption, caption')).toContain('hyphens: manual');
    expect(decls(rules, 'table')).toContain('hyphens: manual');
    expect(decls(rules, 'figcaption, caption').some((d) => d.startsWith('line-height'))).toBe(false);
    expect(decls(rules, '.pt-note').some((d) => d.startsWith('line-height'))).toBe(false);
    // Stated (#1550): a note set after the picture, out of the caption,
    // would take the body's hyphens.
    expect(decls(rules, '.pt-note')).toContain('hyphens: manual');
  });

  it('takes the body hyphens and their own leading when set', () => {
    const rules = rulesOf({
      captionStyle: { hyphenation: true, lineHeight: { value: 1.2, unit: 'em' }, note: { hyphenation: false, lineHeight: { value: 1.1, unit: 'em' } } },
      tableStyle: { hyphenation: true },
      tableStyles: [{ id: 'plain', hyphenation: false }],
    });
    expect(decls(rules, 'figcaption, caption')).toContain('hyphens: auto');
    expect(decls(rules, 'figcaption, caption')).toContain('line-height: 1.2');
    expect(decls(rules, '.pt-note')).toEqual(expect.arrayContaining(['line-height: 1.1', 'hyphens: manual']));
    expect(decls(rules, 'table')).not.toContain('hyphens: manual');
    expect(decls(rules, 'table.pt-table-plain')).toContain('hyphens: manual');
  });

  it('keeps tables upright (horizontal-tb) in vertical-rl books (#2203)', () => {
    const h = decls(rulesOf({}, false), '.pt-table');
    expect(h).not.toContain('writing-mode: horizontal-tb');
    expect(h).toContain('margin: 1em 0');
    const v = decls(rulesOf({}, true), '.pt-table');
    expect(v).toEqual(expect.arrayContaining([
      'writing-mode: horizontal-tb',
      '-epub-writing-mode: horizontal-tb',
      '-webkit-writing-mode: horizontal-tb',
      'margin: 0 1em',
    ]));
  });

  it('inherits container colour for inline emphasis inside table cells, captions and notes (#2227)', () => {
    const rules = rulesOf({
      bodyText: { boldColor: { hex: '#111111', model: 'hex' }, italicColor: { hex: '#222222', model: 'hex' } },
      tableStyle: { headerColor: { hex: '#ffffff', model: 'hex' }, headerBackground: { hex: '#333366', model: 'hex' } },
    });
    const rule = rules.find((r) => r.selector.includes('th em') && r.selector.includes('.pt-note strong'));
    expect(rule?.decls).toContain('color: inherit');
    for (const sel of ['th em', 'th strong', 'td em', 'figcaption em', 'caption strong', '.pt-note em']) {
      expect(rule?.selector).toContain(sel);
    }
  });
});
