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

  it('guards near-white headingStyles and paragraphStyles on bare pages and restores them in dark callouts (#2304)', () => {
    const doc = layOut(
      '# Goodnight {style="back"}\n\n:::paragraphs{style="colophon"}\nColophon.\n:::\n\n:::box{style="dusk"}\n:::paragraphs{style="colophon"}\nInside dusk box.\n:::\n:::',
      {
        ...baseConfig,
        bodyText: { color: hex('#2a2420') },
        headings: { color: hex('#2a2420') },
        headingStyles: [{ id: 'back', color: hex('#fff9ec'), palette: { paper: '#253a63' } }],
        paragraphStyles: [{ id: 'colophon', color: hex('#fff9ec') }],
        calloutStyles: [{ id: 'dusk', backgroundEnabled: true, background: hex('#253a63') }],
      },
    );
    const rules = bookStylesheet(doc.config, '', { vertical: false, calloutParaStyles: ['dusk\u0000colophon'] }).rules;

    expect(decls(rules, '.hs-back')).toContain('color: #2a2420');
    expect(decls(rules, 'aside.pt-callout-dusk .hs-back')).toContain('color: #fff9ec');
    expect(decls(rules, 'p.ps-colophon, div.pt-verse.ps-colophon, div.pt-stanza.ps-colophon')).toContain('color: #2a2420');
    expect(decls(rules, 'aside.pt-callout-dusk p.ps-colophon')).toContain('color: #fff9ec');
  });

  it('guards low-contrast gold inks meant for dark covers while restoring them in dark callouts (#2305)', () => {
    const doc = layOut(
      '# About {style="back"}\n\n:::paragraphs{style="blurb"}\nBlurb.\n:::\n\n:::box{style="velvet"}\n:::paragraphs{style="blurb"}\nInside velvet.\n:::\n:::',
      {
        ...baseConfig,
        bodyText: { color: hex('#2b2320') },
        headings: { color: hex('#2b2320') },
        headingStyles: [{ id: 'back', palette: { paper: '#2a0d10' } }],
        paragraphStyles: [{ id: 'blurb', color: hex('#d9b36c') }],
        calloutStyles: [{ id: 'velvet', backgroundEnabled: true, background: hex('#160c0b') }],
      },
    );
    const rules = bookStylesheet(doc.config, '', { vertical: false, calloutParaStyles: ['velvet\u0000blurb'] }).rules;

    expect(decls(rules, 'p.ps-blurb, div.pt-verse.ps-blurb, div.pt-stanza.ps-blurb')).toContain('color: #2b2320');
    expect(decls(rules, 'aside.pt-callout-velvet p.ps-blurb')).toContain('color: #d9b36c');
  });

  it('guards light body, emphasis, heading and paragraph inks on dark-page books (#2308)', () => {
    const doc = layOut(
      '# Into the Wood\n\n*Past the old oaks.*\n\n:::paragraphs{style="colophon"}\nColophon.\n:::',
      {
        ...baseConfig,
        page: { ...baseConfig.page, backgroundColor: hex('#1c2a1e') },
        bodyText: {
          ...baseConfig.bodyText,
          color: hex('#f4ecd6'),
          boldColor: hex('#a9b98a'),
          italicColor: hex('#f4ecd6'),
          referenceColor: hex('#a9b98a'),
        },
        headings: { color: hex('#f4ecd6'), levels: [{ level: 1, color: hex('#f4ecd6') }] },
        paragraphStyles: [{ id: 'colophon', color: hex('#a9b98a') }],
      },
    );
    const rules = bookStylesheet(doc.config, '', { vertical: false }).rules;

    expect(decls(rules, 'body')).toContain('color: #1c2a1e');
    expect(decls(rules, 'strong, b')).toContain('color: #1c2a1e');
    expect(decls(rules, 'em, i')).toContain('color: #1c2a1e');
    expect(decls(rules, 'a.pt-ref')).toContain('color: #1c2a1e');
    expect(decls(rules, 'h1')).toContain('color: #1c2a1e');
    expect(decls(rules, 'p.ps-colophon, div.pt-verse.ps-colophon, div.pt-stanza.ps-colophon')).toContain('color: #1c2a1e');
  });

  it('restores light ink on styled verse/stanzas inside dark callouts (#2323)', () => {
    const doc = layOut(
      ':::callout{type="finale"}\n:::verse{style="shout" align=start}\nRead this,\n+ envy,\n:::\n:::',
      {
        ...baseConfig,
        bodyText: { color: hex('#171412') },
        paragraphStyles: [{ id: 'shout', color: hex('#f0e7d6'), fontWeight: 900 }],
        calloutStyles: [{ id: 'finale', backgroundEnabled: true, background: hex('#c9281b') }],
      },
    );
    const rules = bookStylesheet(doc.config, '', { vertical: false, calloutParaStyles: ['finale\u0000shout'] }).rules;

    expect(decls(rules, 'p.ps-shout, div.pt-verse.ps-shout, div.pt-stanza.ps-shout')).toContain('color: #171412');
    expect(decls(rules, 'aside.pt-callout-finale div.pt-verse.ps-shout, aside.pt-callout-finale div.pt-stanza.ps-shout')).toContain('color: #f0e7d6');
  });
});
