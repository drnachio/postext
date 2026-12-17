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
});
