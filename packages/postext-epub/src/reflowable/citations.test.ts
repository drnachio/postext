// Citations, cross-references and bibliography styling in reflowable EPUB (#2141).

import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { registerCitationEngine, type CitationEngine, type PostextConfig } from 'postext';
import { baseConfig, layOut } from './__tests__/vdt.js';
import { checkXml } from './__tests__/xml.js';
import { buildReflowablePublication } from './index.js';

const authorDate: CitationEngine = {
  styles: () => [{ id: 'apa', title: 'APA 7', short: 'APA 7', format: 'author-date' }],
  createProcessor: ({ items }) => {
    const byId = (id: string) => items.find((i) => i.id === id);
    let cited: string[] = [];
    return {
      kind: 'in-text',
      numeric: false,
      cite: (clusters) => {
        cited = [...new Set(clusters.flatMap((c) => c.items.map((it) => it.id)))];
        return clusters.map((c) => `(${c.items.map((it) => byId(it.id)?.title ?? it.id).join('; ')})`);
      },
      bibliography: () => ({
        entries: cited.map((id) => ({ id, html: `${byId(id)?.title ?? id}. https://doi.org/10.1000/test` })),
        hangingIndent: true,
        labelColumn: false,
        entrySpacing: 0,
      }),
      citationNumbers: () => new Map(),
    };
  },
};

const MD = `# Chapter {#ch}

See :ref{id="sec-a"} and [@tinker1963].

## Section A {#sec-a}

A paragraph.

:::bibliography{title=""}

:::references{format=bibtex}
@book{tinker1963,
  author = {Tinker, Miles A.}, title = {Legibility of print},
  publisher = {Iowa State University Press}, year = 1963}
:::`;

const styledConfig: PostextConfig = {
  ...baseConfig,
  bodyText: {
    ...baseConfig.bodyText,
    fontSize: { value: 11, unit: 'pt' },
    lineHeight: { value: 16, unit: 'pt' },
    color: { hex: '#1b1b1f', model: 'hex' },
    boldColor: { hex: '#1b1b1f', model: 'hex' },
    referenceColor: { hex: '#22406a', model: 'hex' },
    textAlign: 'justify',
  },
  citations: {
    style: 'apa',
    link: true,
    bibliography: {
      fontSize: { value: 1, unit: 'em' },
      lineHeight: { value: 15, unit: 'pt' },
      hangingIndent: { value: 12.7, unit: 'mm' },
      entrySpacing: { value: 4, unit: 'pt' },
      doi: 'link',
    },
  },
};

describe('reflowable EPUB: bibliography and citation links (#2141)', () => {
  beforeAll(() => registerCitationEngine(authorDate));
  afterAll(() => registerCitationEngine(undefined));

  it('honours citations.bibliography settings and avoids justified rivers', async () => {
    const pub = await buildReflowablePublication([layOut(MD, styledConfig)], {
      layout: 'reflowable',
      metadata: { title: 'Thesis', language: 'en', modified: new Date(Date.UTC(2026, 11, 14)) },
    });
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')!.data);
    expect(css).toMatch(/p\.pt-bib \{[\s\S]*?line-height: 1\.364;[\s\S]*?padding-inline-start: 3\.273em;[\s\S]*?text-indent: -3\.273em;[\s\S]*?margin-block-end: 0\.364em;[\s\S]*?text-align: start;[\s\S]*?hyphens: manual;[\s\S]*?\}/);
    expect(css).toContain('p.pt-bib a {\n  overflow-wrap: anywhere;\n}');
  });

  it('distinguishes citation links from cross-references and keeps referenceColor inside bold', async () => {
    const pub = await buildReflowablePublication([layOut(MD, styledConfig)], {
      layout: 'reflowable',
      metadata: { title: 'Thesis', language: 'en', modified: new Date(Date.UTC(2026, 11, 14)) },
    });
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')!.data);
    const chapter = String(pub.items.find((i) => i.href === 'text/chapter-001.xhtml')!.data);
    expect(checkXml(chapter).errors).toEqual([]);
    expect(css).toContain('a.pt-ref strong, a.pt-ref b, a.pt-ref em, a.pt-ref i {\n  color: inherit;\n}');
    expect(css).toContain('a.pt-cite {\n  color: inherit;\n  text-decoration: none;\n}');
    expect(chapter).toContain('<a class="pt-ref" href="#a-sec-a"><strong>');
    expect(chapter).toContain('<a class="pt-cite" href="#a-ref-tinker1963">(Legibility of print)</a>');
    expect(chapter).toContain('<p id="a-ref-tinker1963" class="pt-bib">');
  });

  it('styles titled bibliography headings with pt-bib-title instead of the internal style (#2146)', async () => {
    const md = MD.replace(':::bibliography{title=""}', ':::bibliography{title="Works Cited"}');
    const pub = await buildReflowablePublication([layOut(md, styledConfig)], {
      layout: 'reflowable',
      metadata: { title: 'Thesis', language: 'en', modified: new Date(Date.UTC(2026, 11, 14)) },
    });
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')!.data);
    const chapter = String(pub.items.find((i) => i.href === 'text/chapter-001.xhtml')!.data);
    expect(checkXml(chapter).errors).toEqual([]);
    expect(chapter).toContain('<p class="pt-bib-title"><strong>Works Cited</strong></p>');
    expect(chapter).not.toContain('ps-__postext-bibliography');
    expect(css).toMatch(/p\.pt-bib-title \{[\s\S]*?text-indent: 0;[\s\S]*?margin-block-start: 1em;[\s\S]*?break-after: avoid;[\s\S]*?\}/);
  });

  it('honours citations.hyphenateNames: false on citation links and blockquote.firstLineIndent (#2153)', async () => {
    const md = `${MD.replace('A paragraph.', 'A paragraph.\n\n> A block quotation without first-line indent.')}`;
    const pub = await buildReflowablePublication([layOut(md, {
      ...styledConfig,
      bodyText: {
        ...styledConfig.bodyText,
        firstLineIndent: { value: 5, unit: 'mm' },
        blockquote: {
          italic: false,
          indent: { value: 2, unit: 'em' },
          firstLineIndent: { value: 0, unit: 'em' },
        },
      },
      citations: { ...styledConfig.citations, hyphenateNames: false },
    })], {
      layout: 'reflowable',
      metadata: { title: 'Essay', language: 'en', modified: new Date(Date.UTC(2026, 11, 14)) },
    });
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')!.data);
    expect(css).toContain('a.pt-cite {\n  color: inherit;\n  text-decoration: none;\n  hyphens: none;\n  -epub-hyphens: none;\n  -webkit-hyphens: none;\n}');
    expect(css).toContain('blockquote p {\n  text-indent: 0;\n}');
  });

  it('separates an untitled bibliography from a preceding paragraph without inflating intra-list gaps (#2154)', async () => {
    const pub = await buildReflowablePublication([layOut(MD, styledConfig)], {
      layout: 'reflowable',
      metadata: { title: 'Reading list', language: 'en', modified: new Date(Date.UTC(2026, 11, 14)) },
    });
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')!.data);
    expect(css).toMatch(/p\.pt-bib \{[\s\S]*?margin-block-start: 0\.6em;[\s\S]*?margin-block-end: 0\.364em;[\s\S]*?\}/);
    expect(css).toContain('p.pt-bib + p.pt-bib, p.pt-bib-title + p.pt-bib {\n  margin-block-start: 0;\n}');
  });
});
