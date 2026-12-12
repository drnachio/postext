import { describe, expect, it } from 'vitest';
import { bitsCompileOptions, crossrefProblems, DEFAULT_JATS_CHOICES, groupJatsWarnings, jatsCompileOptions, loadJatsChoices, saveJatsChoices, type JatsChoices } from './jatsOptions.js';
import { svgSize } from './rasterize.js';

const choices = (over: Partial<JatsChoices> = {}): JatsChoices => ({ ...DEFAULT_JATS_CHOICES, ...over });

describe('JATS dialog options', () => {
  it('maps the choices to the writer settings', () => {
    expect(jatsCompileOptions(choices({ tagSet: 'archiving', version: '1.3', profile: 'scielo', math: 'tex', references: 'mixed', figures: 'tiff' }))).toEqual({
      settings: { tagSet: 'archiving', version: '1.3', profile: 'scielo', math: 'tex', references: 'mixed', figureFormat: 'tiff' },
      output: 'xml',
    });
  });

  it('maps the choices to the BITS writer settings (#2005)', () => {
    expect(bitsCompileOptions(choices({ bitsVersion: '2.1', math: 'mathml', references: 'element', figures: 'png', output: 'pmc' }))).toEqual({
      settings: { version: '2.1', math: 'mathml', references: 'element', figureFormat: 'png' },
    });
  });

  it('asks PMC for PNG figures when the file kept is not one PMC takes', () => {
    expect(jatsCompileOptions(choices({ output: 'pmc' })).settings.figureFormat).toBe('png');
    expect(jatsCompileOptions(choices({ profile: 'pmc' })).settings.figureFormat).toBe('png');
    expect(jatsCompileOptions(choices({ output: 'pmc', figures: 'tiff' })).settings.figureFormat).toBe('tiff');
    expect(jatsCompileOptions(choices({ output: 'meca' })).settings.figureFormat).toBe('original');
  });

  it('passes the Crossref depositor on, trimmed, the landing page only when given', () => {
    const crossref = { depositorName: ' Ana ', depositorEmail: 'ana@example.org', registrant: 'Uni Press', resourceUrl: '' };
    expect(jatsCompileOptions(choices({ output: 'crossref', crossref }))).toMatchObject({
      output: 'crossref', crossref: { depositorName: 'Ana', depositorEmail: 'ana@example.org', registrant: 'Uni Press' },
    });
    expect(jatsCompileOptions(choices({ output: 'crossref', crossref })).crossref).not.toHaveProperty('resourceUrl');
    expect(jatsCompileOptions(choices({ output: 'xml', crossref })).crossref).toBeUndefined();
    expect(crossrefProblems(crossref)).toEqual([]);
    expect(crossrefProblems({ depositorName: '', depositorEmail: 'x', registrant: ' ', resourceUrl: 'example.org' }))
      .toEqual(['depositorName', 'depositorEmail', 'registrant', 'resourceUrl']);
  });

  it('groups the warnings, the structure first', () => {
    const groups = groupJatsWarnings([
      { code: 'missingAltText', message: 'a' },
      { code: 'pmcRule', message: 'b' },
      { code: 'xmlInvalid', message: 'c' },
      { code: 'missingAltText', message: 'd' },
    ]);
    expect(groups.map((g) => [g.group, g.warnings.map((w) => w.message)])).toEqual([
      ['structure', ['c']], ['pmc', ['b']], ['figures', ['a', 'd']],
    ]);
  });

  it('keeps the choices per book', () => {
    const store = new Map<string, string>();
    const ls = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => { store.set(k, v); }, removeItem: (k: string) => { store.delete(k); } };
    const g = globalThis as { window?: unknown; localStorage?: unknown };
    const had = { window: g.window, localStorage: g.localStorage };
    g.window = { localStorage: ls };
    g.localStorage = ls;
    try {
      saveJatsChoices('p1', choices({ output: 'meca', version: '1.3', crossref: { ...DEFAULT_JATS_CHOICES.crossref, registrant: 'R' } }));
      expect(loadJatsChoices('p1')).toMatchObject({ output: 'meca', version: '1.3', crossref: { registrant: 'R' } });
      expect(loadJatsChoices('p2')).toEqual(DEFAULT_JATS_CHOICES);
      store.set('postext-sandbox-jats-export:p3', '{"output":"pdf","tagSet":"archiving"}');
      expect(loadJatsChoices('p3')).toMatchObject({ output: 'xml', tagSet: 'archiving' });
    } finally {
      g.window = had.window;
      g.localStorage = had.localStorage;
    }
  });

  it('reads an SVG size from its attributes or its viewBox', () => {
    expect(svgSize('<svg width="120" height="80px">')).toEqual({ width: 120, height: 80 });
    expect(svgSize('<svg viewBox="0 0 300 150">')).toEqual({ width: 300, height: 150 });
    expect(svgSize('<svg>')).toBeNull();
  });
});
