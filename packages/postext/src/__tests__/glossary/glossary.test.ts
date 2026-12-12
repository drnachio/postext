// Glossaries, abbreviations and symbols (#1961): entries in `:::terms`,
// uses with `:gls{id}`, first-use forms, the list and its pages.
import { describe, expect, it } from 'vitest';
import { applyGlossaryUses, type GlossaryParseContext } from '../../glossary/uses.js';
import { entriesOfMarkdown, termsBlocksOf } from '../../glossary/entries.js';
import { glossaryCarryAfter } from '../../glossary/carry.js';
import { glossaryWarnings } from '../../glossary/warnings.js';
import { DEFAULT_GLOSSARY_CONFIG, resolveGlossaryConfig, stripGlossaryDefaults } from '../../defaults/structure/glossary.js';
import { parseMarkdown } from '../../parse/blockParser.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { buildDocument } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
import type { GlossaryConfig } from '../../types/structure/glossary.js';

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

const TERMS = [
  ':::terms',
  'pdfua:',
  '  short: PDF/UA',
  '  long: PDF for Universal Accessibility',
  '  description: The ISO standard for accessible PDF.',
  'kerning:',
  '  term: kerning',
  '  description: The space between a pair of letters, adjusted.',
  '  seeAlso: tracking',
  'tracking:',
  '  term: tracking',
  '  description: Letter-spacing applied to a whole run.',
  'lambda:',
  '  symbol: $\\lambda$',
  '  description: Wavelength',
  '  unit: nm',
  ':::',
].join('\n');

const ctx = (config: GlossaryConfig = {}, carry?: GlossaryParseContext['carry']): GlossaryParseContext => ({ config: resolveGlossaryConfig(config), ...(carry ? { carry } : {}) });
const read = (md: string, config?: GlossaryConfig) => applyGlossaryUses(md, ctx(config))?.text ?? md;
// The index marks out, and the marks of what the words are (#1988): a
// linked use back to its plain link, an unlinked one to its words.
const strip = (s: string) => s.replace(/:index\{[^}]*\}/g, '')
  .replace(/\[([^\]]*)\]\((#gls-[^\s)]+) \(glsuse\.\w+\.([01])\.[A-Za-z0-9%]*\)\)/g, (_, words: string, href: string, live: string) => (live === '1' ? `[${words}](${href})` : words));

describe('glossary entries', () => {
  it('reads a map keyed by id and a list with ids', () => {
    const entries = entriesOfMarkdown(TERMS);
    expect(entries.map((e) => e.id)).toEqual(['pdfua', 'kerning', 'tracking', 'lambda']);
    expect(entries[2]).toMatchObject({ term: 'tracking' });
    expect(entries[1]!.seeAlso).toEqual(['tracking']);
    const list = entriesOfMarkdown(':::terms\n- id: css\n  short: CSS\n  long: Cascading Style Sheets\n:::');
    expect(list).toEqual([{ id: 'css', short: 'CSS', long: 'Cascading Style Sheets' }]);
  });
  it('skips terms blocks inside code and reports what it cannot read', () => {
    expect(termsBlocksOf('```\n:::terms\nx:\n  term: y\n:::\n```')).toEqual([]);
    const issues: Parameters<typeof entriesOfMarkdown>[1] = [];
    entriesOfMarkdown(':::terms\na: [\n:::\n\n:::terms\na:\n  term: A\n:::\n\n:::terms\na:\n  term: B\n:::', issues);
    expect(issues.map((i) => i.problem)).toEqual(['unreadable', 'duplicate']);
  });
});

describe('glossary uses', () => {
  it('writes the long and short forms on the first use, the short form after', () => {
    const out = strip(read(`${TERMS}\n\nWe tag for :gls{pdfua}. Then :gls{pdfua} again.`));
    expect(out).toContain('We tag for [PDF for Universal Accessibility (PDF/UA)](#gls-pdfua). Then PDF/UA again.');
  });
  it('honours the first-use form, links and explicit forms', () => {
    expect(strip(read(`${TERMS}\n\n:gls{pdfua}`, { firstUse: { form: 'short-long' }, link: 'none' }))).toContain('PDF/UA (PDF for Universal Accessibility)');
    expect(strip(read(`${TERMS}\n\n:gls{pdfua long} :gls{pdfua short}`, { link: 'none' }))).toContain('PDF for Universal Accessibility PDF/UA');
    expect(strip(read(`${TERMS}\n\n:gls{pdfua} :gls{pdfua}`, { link: 'all' }))).toContain('(#gls-pdfua) [PDF/UA](#gls-pdfua)');
  });
  it('capitalises, pluralises and takes the author\'s words', () => {
    const out = strip(read(`${TERMS}\n\n:Gls{kerning} matters. Two :glspl{kerning}. :gls[this standard]{pdfua}.`, { link: 'none' }));
    expect(out).toContain('Kerning matters. Two kernings. this standard.');
  });
  it('sets symbols, leaves code alone and reads headings as later uses', () => {
    const out = read(`${TERMS}\n\n## About :gls{pdfua}\n\nThe \`:gls{pdfua}\` call, :gls{pdfua}; :gls{lambda} in nm.`, { link: 'none' });
    expect(out).toContain('## About PDF/UA\n');
    expect(out).toContain('`:gls{pdfua}`');
    expect(strip(out)).toContain('PDF for Universal Accessibility (PDF/UA)');
    expect(strip(out)).toContain('$\\lambda$ in nm');
  });
  it('marks each use for the list\'s pages, never in a heading', () => {
    const out = read(`${TERMS}\n\n# :gls{pdfua}\n\n:gls{pdfua}`);
    expect(out.match(/:index\{term="pdfua" index="postext-glossary"\}/g)).toHaveLength(1);
  });
  it('counts first uses per chapter or not at all', () => {
    const md = `${TERMS}\n\n# One\n\n:gls{pdfua}\n\n# Two\n\n:gls{pdfua}`;
    expect(strip(read(md, { firstUse: { scope: 'chapter' }, link: 'none' })).match(/\(PDF\/UA\)/g)).toHaveLength(2);
    expect(strip(read(md, { firstUse: { scope: 'none' }, link: 'none' })).match(/\(PDF\/UA\)/g)).toBeNull();
  });
  it('reports an undefined id and prints it', () => {
    const result = applyGlossaryUses('See :gls{nope}.', ctx());
    expect(result?.text).toBe('See nope.');
    expect(result?.issues).toEqual([{ problem: 'undefined', id: 'nope', sourceStart: 4, sourceEnd: 14 }]);
    const warnings = glossaryWarnings('x\n\nSee :gls{nope}.', undefined, undefined, undefined, 10);
    expect(warnings).toEqual([{ kind: 'glossary', problem: 'undefinedTerm', id: 'nope', sourceStart: 17, sourceEnd: 27 }]);
  });
  it('maps offsets of the rewritten text back to the source', () => {
    const md = 'A :gls{x} B';
    const r = applyGlossaryUses(md, ctx({ link: 'none' }, { entries: [{ id: 'x', term: 'ex' }] }))!;
    const b = r.text.lastIndexOf('B');
    expect(md[r.toOriginal(b)]).toBe('B');
  });
});

describe('glossary across chapters', () => {
  it('carries entries and first uses to the next chapter', () => {
    const resolved = resolveAllConfig({});
    const carry = glossaryCarryAfter(`${TERMS}\n\n:gls{pdfua}`, resolved);
    expect(carry?.used).toEqual(['pdfua']);
    expect(carry?.entries).toHaveLength(4);
    const next = applyGlossaryUses('Again :gls{pdfua}.', ctx({ link: 'none' }, carry))!;
    expect(strip(next.text)).toBe('Again PDF/UA.');
  });
  it('parses with the carry from the parse options', () => {
    const blocks = parseMarkdown('Use :gls{css}.', { glossary: { ...ctx({ link: 'none' }, { entries: [{ id: 'css', short: 'CSS', long: 'Cascading Style Sheets' }] }), key: 'k' } });
    expect(blocks[0]!.spans.map((s) => s.text).join('')).toBe('Use Cascading Style Sheets (CSS).');
  });
});

describe('index marks in rewritten text', () => {
  it('point into the Markdown after a use rewrote the text before them', () => {
    const md = 'A :gls{x} and more words :index[here]{term="t"} end.';
    const blocks = parseMarkdown(md, { glossary: { ...ctx({ link: 'none' }, { entries: [{ id: 'x', short: 'X', long: 'Ex long form' }] }), key: 'k' } });
    const mark = blocks[0]!.indexMarks!.find((m) => m.path[0] === 't')!;
    expect(md.slice(mark.anchor, mark.anchor + 4)).toBe('here');
  });
});

describe('glossary config', () => {
  it('resolves and strips defaults', () => {
    expect(resolveGlossaryConfig(undefined)).toEqual(DEFAULT_GLOSSARY_CONFIG);
    expect(stripGlossaryDefaults({ link: 'first', onlyUsed: false, firstUse: { scope: 'book', form: 'short-long' } })).toEqual({ onlyUsed: false, firstUse: { form: 'short-long' } });
    expect(stripGlossaryDefaults({ link: 'first' })).toBeUndefined();
  });
});

describe('the glossary list', () => {
  const MD = [
    TERMS,
    '',
    '# Accessible type',
    '',
    'A file that meets :gls{pdfua} is tagged. :Gls{kerning} is set by the font.',
    '',
    '# Glossary',
    '',
    ':::glossary',
    '',
    '# Symbols',
    '',
    ':::glossary{list=symbols}',
  ].join('\n');
  const paragraphs = (md: string, config = {}) => {
    const doc = buildDocument({ markdown: md }, config, createMeasurementCache());
    return { doc, entries: doc.blocks.filter((b) => b.glossEntry !== undefined).map((b) => ({ id: b.glossEntry, text: (b.lines ?? []).map((l) => (l.segments ?? []).map((s) => s.text).join('')).join(' ') })) };
  };
  it('lists the entries used, sorted, with their pages, and anchors each', () => {
    const { doc, entries } = paragraphs(MD);
    expect(entries.map((e) => e.id)).toEqual(['kerning', 'pdfua']);
    expect(entries[0]!.text).toMatch(/^kerning/);
    expect(entries[0]!.text).toContain('tracking');
    expect(entries[1]!.text).toMatch(/PDF\/UA/);
    expect(entries[1]!.text).toMatch(/accessible PDF, 1\.$/);
    expect(entries[0]!.text).toMatch(/, 1\. See also tracking$/);
    expect(doc.anchors?.some((a) => a.id === 'gls-pdfua')).toBe(true);
  });
  it('lists every entry when onlyUsed is off, symbols in their own list', () => {
    const { entries } = paragraphs(MD, { glossary: { onlyUsed: false } });
    expect(entries.map((e) => e.id)).toEqual(['kerning', 'pdfua', 'tracking', 'lambda']);
    expect(entries[3]!.text).toContain('Wavelength');
    expect(entries[3]!.text).toContain('nm');
  });
});
