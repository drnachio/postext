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
    expect(body).toContain('<a class="pt-ref" href="#a-gls-kerning"><dfn>kerning</dfn>.</a>');
    expect(body).not.toContain('<p class="pt-gls"');
  });
});
