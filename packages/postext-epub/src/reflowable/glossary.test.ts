// Glossaries in the reflowable rendition (#1988): an abbreviation's short
// form in `<abbr title>`, a term's first use in `<dfn>`, and the printed
// list as a definition list in a glossary section.

import { describe, expect, it } from 'vitest';
import { layOut } from './__tests__/vdt.js';
import { checkXml } from './__tests__/xml.js';
import { buildReflowablePublication } from './index.js';

const TERMS = `:::terms
pdfua:
  short: PDF/UA
  long: PDF for Universal Accessibility
  description: The ISO standard for accessible PDF.
kerning:
  term: kerning
  description: The space between a pair of letters.
:::`;

async function chapterOf(markdown: string): Promise<string> {
  const pub = await buildReflowablePublication([layOut(markdown)], {
    layout: 'reflowable',
    metadata: { title: 'Glossary', language: 'en', modified: new Date(Date.UTC(2026, 11, 12)) },
  });
  const chapter = pub.items.find((i) => i.href === 'text/chapter-001.xhtml')!.data as string;
  expect(checkXml(chapter).errors).toEqual([]);
  return /<body>([\s\S]*)<\/body>/.exec(chapter)![1]!.replace(/\n/g, '');
}

describe('glossary semantics in the reflowable EPUB (#1988)', () => {
  it('writes an abbreviation\'s short form as <abbr title>, a term\'s first use as <dfn>', async () => {
    const body = await chapterOf(`${TERMS}\n\nWe tag for :gls{pdfua}. Then :gls{pdfua} again, and :gls{kerning} once.`);
    expect(body).toContain('<abbr title="PDF for Universal Accessibility">PDF/UA</abbr>');
    expect(body).toContain('<dfn>kerning</dfn> once.');
    // The first use spells the long form out: no <abbr>.
    expect(body.match(/<abbr /g)).toHaveLength(1);
  });

  it('writes the list as a definition list in a glossary section', async () => {
    const body = await chapterOf(`${TERMS}\n\nWe tag for :gls{pdfua} and :gls{kerning}.\n\n:::glossary\n`);
    expect(body).toContain('<section epub:type="glossary" role="doc-glossary" class="pt-glossary"><dl class="pt-gls">');
    expect(body).toMatch(/<div><dt epub:type="glossterm" id="[^"]+"><dfn><strong>kerning<\/strong><\/dfn><\/dt><dd epub:type="glossdef">/);
    expect(body.match(/<dt /g)).toHaveLength(2);
    // A use links to its entry; a full stop glued to the words stays out of the <dfn>.
    expect(body).toContain('<a class="pt-gls-ref" href="#a-gls-kerning"><dfn>kerning</dfn>.</a>');
    expect(body).not.toContain('<p class="pt-gls"');
  });

  it('honours glossary.paragraphStyle, bold-italic colour precedence, and silent prose glossary links (#2370)', async () => {
    const md = `${TERMS}
:::terms
lambda:
  symbol: "*λ*"
  description: Wavelength
  unit: nm
:::

We tag for :gls{pdfua} at :gls{lambda} and :gls{kerning}.

:::glossary{list=abbreviations}

:::glossary{list=symbols}

:::glossary{list=main}
`;
    const pub = await buildReflowablePublication([layOut(md, {
      bodyText: {
        fontSize: { value: 10.5, unit: 'pt' },
        lineHeight: { value: 15, unit: 'pt' },
        color: { hex: '#1d211c', model: 'hex' },
        boldColor: { hex: '#1d211c', model: 'hex' },
        italicColor: { hex: '#1d211c', model: 'hex' },
        referenceColor: { hex: '#2f6b3a', model: 'hex' },
        referenceBold: true,
        textAlign: 'justify',
      },
      paragraphStyles: [{
        id: 'entry',
        fontSize: { value: 9.5, unit: 'pt' },
        lineHeight: { value: 13, unit: 'pt' },
        color: { hex: '#1d211c', model: 'hex' },
        boldColor: { hex: '#2f6b3a', model: 'hex' },
        textAlign: 'left',
        hangingIndent: { value: 6, unit: 'mm' },
        spaceBetween: { value: 4, unit: 'pt' },
        hyphenation: false,
      }],
      glossary: { paragraphStyle: 'entry' },
    })], {
      layout: 'reflowable',
      metadata: { title: 'Thesis', language: 'en', modified: new Date(Date.UTC(2026, 11, 17)) },
    });
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')!.data);
    const chapter = String(pub.items.find((i) => i.href === 'text/chapter-001.xhtml')!.data);
    expect(checkXml(chapter).errors).toEqual([]);
    expect(chapter).toContain('<a class="pt-gls-ref" href="#a-gls-pdfua">');
    expect(chapter).toContain('<dfn><strong><em>λ</em></strong></dfn>');
    expect(css).toContain('strong em, strong i, b em, b i {\n  color: inherit;\n}');
    expect(css).toContain('a.pt-gls-ref {\n  color: inherit;\n  text-decoration: none;\n}');
    expect(css).toMatch(/dl\.pt-gls \{[\s\S]*?font-size: 0\.905em;[\s\S]*?line-height: 1\.368;[\s\S]*?text-align: start;[\s\S]*?hyphens: none;[\s\S]*?\}/);
    expect(css).toContain('dl.pt-gls > div {\n  padding-inline-start: 1.79em;\n  text-indent: -1.79em;\n  margin-block-end: 0.421em;\n}');
    expect(css).toContain('dl.pt-gls strong, dl.pt-gls b {\n  color: #2f6b3a;\n}');
    expect(css).toContain('dl.pt-gls strong em, dl.pt-gls strong i, dl.pt-gls b em, dl.pt-gls b i {\n  color: inherit;\n}');
  });

  it('places glossary.margin notes after the defining paragraph in styled asides and coalesces multi-word italic <dfn> (#2387)', async () => {
    const md = `:::terms
mineral:
  term: mineral
  description: A natural solid with an ordered atomic structure.
magma:
  term: magma
  description: Molten rock below the surface.
igneous:
  term: igneous rock
  description: Rock formed when magma or lava cools.
:::

# The rock cycle

Opening intro before any term is defined.

## Minerals

Earth is built from :gls{mineral}.

## Fire

Hot :gls{magma} forms :gls{igneous}.
`;
    const pub = await buildReflowablePublication([layOut(md, {
      page: {
        sizePreset: 'custom',
        width: { value: 200, unit: 'mm' },
        height: { value: 260, unit: 'mm' },
        dpi: 150,
        margins: {
          top: { value: 20, unit: 'mm' },
          bottom: { value: 24, unit: 'mm' },
          left: { value: 18, unit: 'mm' },
          right: { value: 58, unit: 'mm' },
          mirror: true,
        },
      },
      bodyText: {
        fontFamily: 'Literata',
        fontSize: { value: 9.5, unit: 'pt' },
        lineHeight: { value: 14, unit: 'pt' },
        color: { hex: '#1f2326', model: 'hex' },
        boldColor: { hex: '#1f2326', model: 'hex' },
        italicColor: { hex: '#2e5a73', model: 'hex' },
      },
      paragraphStyles: [{
        id: 'gloss',
        fontFamily: 'Fira Sans',
        fontSize: { value: 7.5, unit: 'pt' },
        lineHeight: { value: 10, unit: 'pt' },
        color: { hex: '#1f2326', model: 'hex' },
        boldColor: { hex: '#2e5a73', model: 'hex' },
        textAlign: 'left',
        firstLineIndent: { value: 0, unit: 'pt' },
        hyphenation: false,
      }],
      glossary: {
        firstUse: { scope: 'book', italic: true },
        link: 'none',
        margin: {
          enabled: true,
          use: 'first',
          side: 'outer',
          paragraphStyle: 'gloss',
          gap: { value: 6, unit: 'mm' },
          width: { value: 44, unit: 'mm' },
          spacing: { value: 5, unit: 'pt' },
          maxLines: 7,
          fallback: 'footnote',
        },
      },
    })], {
      layout: 'reflowable',
      metadata: { title: 'Rock cycle', language: 'en', modified: new Date(Date.UTC(2026, 11, 17)) },
    });
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')!.data);
    const chapter = String(pub.items.find((i) => i.href === 'text/chapter-001.xhtml')!.data);
    expect(checkXml(chapter).errors).toEqual([]);
    // Opening intro comes immediately after <h1>, never preceded by margin notes.
    expect(chapter.indexOf('Opening intro')).toBeLessThan(chapter.indexOf('pt-margin-gloss'));
    // Mineral definition sits directly after the paragraph that introduces mineral.
    expect(chapter).toMatch(/built from <dfn><em>mineral<\/em><\/dfn>\.<\/p>\n<aside class="pt-margin-gloss">\n<p><strong>mineral<\/strong> A natural solid/);
    // Multi-word italic term coalesces into a single <dfn><em> element, followed by grouped notes.
    expect(chapter).toContain('<dfn><em>igneous rock</em></dfn>');
    expect(chapter).toMatch(/forms <dfn><em>igneous rock<\/em><\/dfn>\.<\/p>\n<aside class="pt-margin-gloss">\n<p><strong>magma<\/strong>[\s\S]*?<\/p>\n<p><strong>igneous rock<\/strong>[\s\S]*?<\/p>\n<\/aside>/);
    // Stylesheet honours margin.paragraphStyle for aside.pt-margin-gloss.
    expect(css).toMatch(/aside\.pt-margin-gloss \{[\s\S]*?border-inline-start: 2px solid #2e5a73;[\s\S]*?font-family: "Fira Sans"[\s\S]*?hyphens: none;[\s\S]*?\}/);
    expect(css).toContain('aside.pt-margin-gloss strong, aside.pt-margin-gloss b {\n  color: #2e5a73;\n}');
  });
});
