// What the words of a glossary use are (#1988): an abbreviation's short
// form carries its expansion, a term's first use is its defining use, an
// entry's headword is the list's term. From the rewritten text through the
// parsed spans and the laid-out segments to the HTML.
import { describe, expect, it } from 'vitest';
import { applyGlossaryUses } from '../../glossary/uses.js';
import { glossUseTitle, readGlossDestination } from '../../glossary/mark.js';
import { resolveGlossaryConfig } from '../../defaults/structure/glossary.js';
import { parseMarkdown } from '../../parse/blockParser.js';
import { buildDocument } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { renderToHtml } from '../../html-backend/html-backend.js';
import type { GlossaryConfig } from '../../types/structure/glossary.js';
import type { VDTDocument, VDTLineSegment } from '../../index.js';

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
  '  long: PDF for *Universal* Accessibility',
  '  description: The ISO standard for accessible PDF.',
  'kerning:',
  '  term: kerning',
  '  description: The space between a pair of letters.',
  ':::',
].join('\n');

const ctx = (config: GlossaryConfig = {}) => ({ config: resolveGlossaryConfig(config) });
const read = (md: string, config?: GlossaryConfig) => applyGlossaryUses(md, ctx(config))!.text;
const segments = (doc: VDTDocument): VDTLineSegment[] => doc.blocks.flatMap((b) => b.lines.flatMap((l) => l.segments ?? []));

describe('the mark of a use in the text', () => {
  it('round-trips its role, link and expansion', () => {
    const title = glossUseTitle('abbr', false, 'PDF (Universal) "Access"');
    expect(title).toMatch(/^\(glsuse\.abbr\.0\.[A-Za-z0-9%]+\)$/);
    expect(readGlossDestination(`#gls-pdfua ${title}`)).toEqual({ href: '', mark: { id: 'pdfua', role: 'abbr', expansion: 'PDF (Universal) "Access"' } });
    expect(readGlossDestination(`#gls-k ${glossUseTitle('dfn', true)}`)).toEqual({ href: '#gls-k', mark: { id: 'k', role: 'dfn' } });
    expect(readGlossDestination('#gls-k')).toBeUndefined();
    expect(readGlossDestination('https://x.org (glsuse.dfn.1.)')).toBeUndefined();
  });

  it('marks a short form and a term\'s first use, nothing else', () => {
    const out = read(`${TERMS}\n\n:gls{pdfua}, :gls{pdfua}, :gls{kerning}, :gls{kerning}, :gls[own]{pdfua}.`);
    expect(out.match(/glsuse\.abbr/g)).toHaveLength(1);
    expect(out.match(/glsuse\.dfn/g)).toHaveLength(1);
    // The expansion is plain text: the long form's emphasis is dropped.
    expect(out).toContain('[PDF/UA](#gls-pdfua (glsuse.abbr.0.PDF%20for%20Universal%20Accessibility))');
    expect(out).toContain('[kerning](#gls-kerning (glsuse.dfn.1.))');
  });

  it('leaves headings and uses inside a link\'s text unmarked', () => {
    const out = read(`${TERMS}\n\n## :gls{pdfua}\n\nSee [the :gls{pdfua} rules](https://example.org) and :gls{pdfua short}.`, { link: 'none' });
    expect(out).toContain('## PDF/UA\n');
    expect(out).toContain('PDF for *Universal* Accessibility (PDF/UA) rules](https://example.org)');
    expect(out.match(/glsuse/g)).toHaveLength(1);
  });
});

describe('a use in the parsed spans', () => {
  it('rides on a link range: live when the use links, without a target when not', () => {
    const blocks = parseMarkdown(`${TERMS}\n\n:gls{kerning} and :gls{pdfua}, :gls{pdfua}.`, { glossary: { ...ctx(), key: 'k' } });
    const para = blocks.find((b) => b.type === 'paragraph')!;
    expect(para.text).toBe('kerning and PDF for Universal Accessibility (PDF/UA), PDF/UA.');
    const links = para.spans.flatMap((s) => s.links ?? []);
    expect(links.find((l) => l.gloss?.role === 'dfn')).toMatchObject({ href: '#gls-kerning', gloss: { id: 'kerning' } });
    expect(links.find((l) => l.gloss?.role === 'abbr')).toMatchObject({ href: '', gloss: { id: 'pdfua', expansion: 'PDF for Universal Accessibility' } });
  });
});

describe('a use on the laid-out lines and in the HTML', () => {
  const doc = buildDocument({ markdown: `${TERMS}\n\nWe tag for :gls{pdfua}. Then :gls{pdfua}. And :gls{kerning} once.\n\n:::glossary\n` }, {}, createMeasurementCache());

  it('stamps the segments, a full stop glued to the words left out', () => {
    const segs = segments(doc);
    const abbr = segs.find((s) => s.gloss?.role === 'abbr')!;
    expect(abbr.text).toBe('PDF/UA.');
    expect(abbr.gloss).toMatchObject({ id: 'pdfua', expansion: 'PDF for Universal Accessibility', from: 0, to: 6 });
    // The unlinked short form is no link.
    expect(abbr.href).toBeUndefined();
    expect(segs.find((s) => s.gloss?.role === 'dfn')).toMatchObject({ href: '#gls-kerning' });
    expect(segs.filter((s) => s.gloss?.role === 'head').map((s) => s.text)).toEqual(['kerning', 'PDF/UA']);
  });

  it('writes <abbr title> and <dfn> without changing the look', () => {
    const html = renderToHtml(doc);
    expect(html).toMatch(/<abbr title="PDF for Universal Accessibility" style="text-decoration:none;"><span [^>]*>PDF\/UA\.<\/span><\/abbr>/);
    // The first use of a term, inside its link; and the two headwords.
    expect(html).toMatch(/<a [^>]*><dfn style="font-style:inherit;">(<span [^>]*>[^<]*<\/span>)+<\/dfn><\/a>/);
    expect(html.match(/<dfn /g)).toHaveLength(3);
  });
});
