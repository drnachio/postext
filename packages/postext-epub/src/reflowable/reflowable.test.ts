import { describe, expect, it } from 'vitest';
import { initMathEngine } from 'postext';
import type { PostextConfig, Resource, VDTBlock, VDTDocument, VDTLine, VDTLineSegment } from 'postext';
import { PNG, baseConfig, layOut, layOutBook, pt } from './__tests__/vdt.js';
import { checkXml, xmlText } from './__tests__/xml.js';
import { buildReflowablePublication } from './index.js';
import { buildOpf } from '../package/pack.js';
import { appendLine, appendLines, type InlineContext, type TextSink } from './inline.js';
import type { EpubPublication, RenderToEpubOptions } from '../types.js';
import { textOfMarkup } from './__tests__/markup.js';

const para = 'Body text that runs on for a while so the page fills and the paragraph wraps over several lines. ';

const resources: Resource[] = [
  {
    id: 'f1', typeId: 'figure', kind: 'bitmap', caption: 'A square.', note: 'Drawn for the test.', altText: 'A red square on white',
    createdAt: 0, updatedAt: 0, bitmap: { fileId: 'f1.png', format: 'png', width: 400, height: 300 },
  },
  {
    id: 't1', typeId: 'table', kind: 'table', caption: 'Sizes.', createdAt: 0, updatedAt: 0,
    table: {
      model: {
        headerRowCount: 1,
        rows: [
          [{ content: 'Size' }, { content: 'Width' }, { content: 'Note' }],
          [{ content: 'Small' }, { content: '10' }, { content: '**tight**' }],
          [{ content: 'Both', colSpan: 2 }, { content: '', hiddenBy: { row: 2, col: 0 } }, { content: 'merged' }],
        ],
      },
    },
  },
];

const options = (extra: Partial<RenderToEpubOptions> = {}): RenderToEpubOptions => ({
  layout: 'reflowable',
  metadata: { title: 'Sample book', language: 'en-US', modified: new Date(Date.UTC(2026, 9, 4)) },
  resourceBytes: (fileId) => (fileId === 'f1.png' ? { bytes: PNG, mediaType: 'image/png' } : undefined),
  ...extra,
});

async function render(docs: VDTDocument[], extra?: Partial<RenderToEpubOptions>) {
  const pub = await buildReflowablePublication(docs, options(extra));
  const files = new Map<string, string>();
  for (const item of pub.items) {
    if (item.mediaType === 'application/xhtml+xml') files.set(item.href, item.data as string);
  }
  return { pub, files, all: [...files.values()].join('\n') };
}

/** Every content document is well formed, and every link inside the book
 *  lands on an id that exists. */
function expectSound(pub: EpubPublication, files: Map<string, string>): void {
  const ids = new Map<string, string[]>();
  const checks = new Map([...files].map(([href, xml]) => [href, checkXml(xml)]));
  for (const [href, check] of checks) {
    expect(check.errors, href).toEqual([]);
    ids.set(href, check.ids);
  }
  const resolve = (from: string, ref: string): [string, string] | undefined => {
    if (/^[a-z]+:/i.test(ref)) return undefined;
    const [path, frag] = ref.split('#') as [string, string | undefined];
    const dir = from.split('/').slice(0, -1);
    for (const part of path ? path.split('/') : []) {
      if (part === '..') dir.pop();
      else dir.push(part);
    }
    const target = path ? dir.join('/') : from;
    return [target, frag ?? ''];
  };
  for (const [href, check] of checks) {
    for (const ref of check.refs) {
      const r = resolve(href, ref);
      if (!r || !r[1]) continue;
      expect(ids.get(r[0]) ?? [], `${href} → ${ref}`).toContain(r[1]);
    }
  }
  for (const p of [...pub.pageList, ...flatToc(pub.toc), ...pub.landmarks]) {
    const [file, frag] = p.href.split('#') as [string, string | undefined];
    expect(files.has(file), p.href).toBe(true);
    if (frag) expect(ids.get(file), p.href).toContain(frag);
  }
}

function flatToc(points: EpubPublication['toc']): { href: string }[] {
  return points.flatMap((p) => [p, ...flatToc(p.children ?? [])]);
}

const ctx = (lang = 'en'): InlineContext => ({ doc: 0, lang, basePx: 16, noteRef: () => true });

const seg = (text: string, extra: Partial<VDTLineSegment> = {}): VDTLineSegment => ({ kind: 'text', text, width: 0, ...extra });
const space = (): VDTLineSegment => ({ kind: 'space', text: ' ', width: 0 });
const line = (segments: VDTLineSegment[], extra: Partial<VDTLine> = {}): VDTLine => ({
  text: segments.map((s) => s.text).join(''),
  bbox: { x: 0, y: 0, width: 0, height: 0 },
  baseline: 0,
  hyphenated: false,
  segments,
  ...extra,
});
const joined = (lines: VDTLine[], lang = 'en'): string => {
  const sink: TextSink = { inl: [] };
  for (const l of lines) appendLine(sink, l, ctx(lang));
  return sink.inl.map((i) => (i.t === 'text' ? i.text : '')).join('');
};

describe('chips in headings (#1100)', () => {
  it('writes the chip in the heading and leaves it out of the contents', async () => {
    const doc = layOut('# :chip[///]{style=mark} Title\n\nText.', { ...baseConfig, chipStyles: [{ id: 'mark' }] });
    const { all } = await render([doc]);
    expect(all).toMatch(/<h1[^>]*>(?:<span epub:type="pagebreak"[^>]*><\/span>)?<span class="pt-chip pt-chip-mark">\/\/\/<\/span> Title<\/h1>/);
    expect(all).not.toContain('\uE1A0');
    // The navigation and the chapter file's title read the title alone.
    expect(all).toContain('<title>Title</title>');
  });
});

describe('swatch shapes (#1104)', () => {
  it('writes the size, outline, corners and gap of a swatch in ems', async () => {
    const doc = layOut('Key :swatch{color="#e8b04a" size=1em border="0.1em #334455" radius=0.2em gap=0.3em}Farmland and :swatch{color="#7fb2d9"} water.', baseConfig);
    const { all } = await render([doc]);
    expect(all).toMatch(/<span class="pt-swatch" role="img" aria-label="#e8b04a" style="background-color:#e8b04a;width:1em;height:1em;box-sizing:border-box;border-width:0\.1em;border-color:#334455;border-radius:0\.2em;margin-inline-end:0\.3em"><\/span>/);
    expect(all).toContain('<span class="pt-swatch" role="img" aria-label="#7fb2d9" style="background-color:#7fb2d9"></span>');
  });
});

describe('joining lines', () => {
  it('joins lines with a space and drops the hyphen a break added', () => {
    expect(joined([
      line([seg('of'), space(), seg('extraordinar-')], { hyphenated: true }),
      line([seg('ily'), space(), seg('long')]),
      line([seg('words.')]),
    ])).toBe('of extraordinarily long words.');
  });

  it('keeps a hyphen the text carries and adds no space after it', () => {
    expect(joined([line([seg('a'), space(), seg('meta-')], { hyphenated: true, hardHyphen: true }), line([seg('analysis')])])).toBe('a meta-analysis');
    // A breaker that does not flag the hyphen: still no space.
    expect(joined([line([seg('well-')]), line([seg('known')])])).toBe('well-known');
  });

  it('drops the hyphen a compound repeats on the next line', () => {
    expect(joined([
      line([seg('vencer-')], { hyphenated: true, hardHyphen: true }),
      line([seg('-se'), space(), seg('así')], { repeatedHyphen: true }),
    ])).toBe('vencer-se así');
  });

  it('gives a Catalan l·l its middle dot back', () => {
    expect(joined([line([seg('una'), space(), seg('il-')], { hyphenated: true }), line([seg('lusió')])], 'ca')).toBe('una il·lusió');
    expect(joined([line([seg('il-')], { hyphenated: true }), line([seg('lusion')])], 'en')).toBe('illusion');
  });

  it('joins Chinese lines with nothing between them', () => {
    expect(joined([line([seg('天地玄黄')]), line([seg('宇宙洪荒')])])).toBe('天地玄黄宇宙洪荒');
    expect(joined([line([seg('我用')]), line([seg('Python')])])).toBe('我用Python');
  });

  it('keeps a line break inside a paragraph (a line marked its last with more after it)', () => {
    const sink: TextSink = { inl: [] };
    appendLines(sink, [line([seg('Roses'), space(), seg('red,')], { isLastLine: true }), line([seg('violets')], { isLastLine: true })], ctx());
    expect(sink.inl.map((i) => (i.t === 'text' ? i.text : i.t === 'raw' ? i.xhtml : '')).join('')).toBe('Roses red,<br/>violets');
  });

  it('keeps a forced line break (#620), across a page break too', () => {
    const sink: TextSink = { inl: [] };
    appendLines(sink, [line([seg('Roses'), space(), seg('red,')], { isLastLine: true, hardBreak: true })], ctx());
    // The next fragment of the paragraph, on the next page.
    appendLines(sink, [line([seg('violets')]), line([seg('blue.')], { isLastLine: true })], ctx());
    expect(sink.inl.map((i) => (i.t === 'text' ? i.text : i.t === 'raw' ? i.xhtml : '')).join('')).toBe('Roses red,<br/>violets blue.');
  });

  it('writes a forced line break of the text as <br/> (#620)', async () => {
    const { all } = await render([layOut(`First line\\\nand the paragraph goes on.\n\n${para}`)]);
    expect(all).toContain('First line<br/>and the paragraph goes on.');
  });

  it('sets ruby without the <rp> brackets EPUB discourages', () => {
    const sink: TextSink = { inl: [] };
    appendLine(sink, line([seg('漢', { ruby: { text: 'ㄏㄢˋ', position: 'right' } as VDTLineSegment['ruby'] })]), ctx('zh-Hant'));
    const xhtml = sink.inl.map((i) => (i.t === 'raw' ? i.xhtml : i.t === 'text' ? i.text : '')).join('');
    expect(xhtml).toBe('<ruby class="pt-ruby-right pt-ruby-zhuyin">漢<rt>ㄏㄢˋ</rt></ruby>');
  });

  it('leaves out the kashidas justification stretched a line with', () => {
    expect(joined([line([seg('كتـــاب')], { kashida: 3 })])).toBe('كتاب');
  });
});

describe('side lines (傍線, #421)', () => {
  it('mark the run with its style and side, drawn by text-decoration', async () => {
    const docs = [layOut('A :sideline[side line]{style="wavy" pos="over"} and :sideline[plain] text.')];
    const { pub, all } = await render(docs);
    expect(all).toContain('<span class="pt-side pt-side-over pt-side-wavy">side line</span>');
    expect(all).toContain('<span class="pt-side">plain</span>');
    const css = pub.items.filter((i) => i.mediaType === 'text/css').map((i) => String(i.data)).join('\n');
    expect(css).toMatch(/\.pt-side \{[^}]*text-decoration-line: underline;[^}]*text-decoration-skip-ink: none;[^}]*text-underline-position: under left/);
    expect(css).toMatch(/\.pt-side\.pt-side-over \{[^}]*text-decoration-line: overline/);
    for (const style of ['double', 'wavy', 'dotted']) expect(css).toContain(`.pt-side.pt-side-${style} {`);
  });
});

describe('kanbun marks (訓点, #430)', () => {
  it('raise the 送り仮名 after their character, lower the 返り点, a 竪点 as a hyphen; only the 送り仮名 read', async () => {
    const docs = [layOut(':kunten[學]{okuri="ビテ"}而:kunten[敬]{tate kaeri="二"}祭:kunten[:ruby[未]{rt="いま"}]{kaeri="レ" okuri="ダ"}嘗')];
    const { pub, all } = await render(docs);
    expect(all).toContain('<span class="pt-kunten">學<span class="pt-okuri">ビテ</span></span>');
    expect(all).toContain('<span class="pt-kunten">敬<span class="pt-kaeri" aria-hidden="true">二</span><span class="pt-tate" aria-hidden="true">‐</span></span>');
    expect(all).toContain('<span class="pt-kunten"><ruby>未<rt>いま</rt></ruby><span class="pt-okuri">ダ</span><span class="pt-kaeri" aria-hidden="true">レ</span></span>');
    const css = pub.items.filter((i) => i.mediaType === 'text/css').map((i) => String(i.data)).join('\n');
    expect(css).toMatch(/\.pt-kunten \{[^}]*white-space: nowrap/);
    expect(css).toMatch(/\.pt-okuri, \.pt-kaeri \{[^}]*font-size: 0\.5em/);
    expect(css).toMatch(/\.pt-okuri \{[^}]*vertical-align: super/);
    expect(css).toMatch(/\.pt-kaeri \{[^}]*vertical-align: sub/);
    expect(css).toMatch(/\.pt-tate \{[^}]*font-size: 0\.5em/);
  });

  it('honours cjk.kunten colour (or cjk.annotationColor) and fontSize (#2192)', async () => {
    const cfg = {
      ...baseConfig,
      locale: 'ja',
      cjk: {
        kunten: {
          fontSize: { value: 0.45, unit: 'em' as const },
          color: { hex: '#c0392b', model: 'hex' as const },
        },
      },
    };
    const docs = [layOut(':kunten[習]{kaeri="レ" okuri="フ"}:kunten[敬]{tate kaeri="二"}', cfg)];
    const { pub } = await render(docs);
    const css = pub.items.filter((i) => i.mediaType === 'text/css').map((i) => String(i.data)).join('\n');
    expect(css).toMatch(/\.pt-okuri, \.pt-kaeri \{[^}]*font-size: 0\.45em;[^}]*color: #c0392b/);
    expect(css).toMatch(/\.pt-tate \{[^}]*font-size: 0\.45em;[^}]*color: #c0392b/);

    const fallbackCfg = {
      ...baseConfig,
      locale: 'ja',
      cjk: { annotationColor: { hex: '#a03020', model: 'hex' as const } },
    };
    const { pub: fallbackPub } = await render([layOut(':kunten[習]{kaeri="レ"}', fallbackCfg)]);
    const fallbackCss = fallbackPub.items.filter((i) => i.mediaType === 'text/css').map((i) => String(i.data)).join('\n');
    expect(fallbackCss).toMatch(/\.pt-okuri, \.pt-kaeri \{[^}]*font-size: 0\.5em;[^}]*color: #a03020/);
  });
});

describe('buildReflowablePublication', () => {
  it('writes one sound content document per chapter, with page starts and navigation', async () => {
    const docs = layOutBook([
      ['# Opening chapter {#intro}', '', `See :ref{id=f1} and :ref{id=t1}. ${para.repeat(40)}`, '', '### Skipped level', '', para.repeat(3)].join('\n'),
      ['# Closing', '', 'Back to the [opening](#intro).'].join('\n'),
    ], baseConfig, resources);
    const { pub, files, all } = await render(docs);
    expect([...files.keys()]).toEqual(['text/chapter-001.xhtml', 'text/chapter-002.xhtml']);
    expect(pub.spine.map((s) => s.idref)).toEqual(['chapter-001', 'chapter-002']);
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    // Headings never skip a level, while preserving original visual level via .pt-hl-N.
    expect(ch1).toMatch(/<h1 id="a-intro">/);
    expect(ch1).toMatch(/<h2 id="h-\d+" class="pt-hl-3">.*Skipped level<\/h2>/);
    // One paragraph for the long one, its later pages starting inside it.
    const long = /<p>See [\s\S]*?<\/p>/.exec(ch1)![0];
    expect(long).toContain('epub:type="pagebreak"');
    expect(long.match(/Body text/g)).toHaveLength(40);
    // Every printed page is in the page list, in order, with its label.
    const pages = docs.flatMap((d) => d.pages.map((p) => p.pageLabel));
    expect(pub.pageList.map((p) => p.label)).toEqual(pages);
    // The cross-reference into the other chapter.
    expect(files.get('text/chapter-002.xhtml')).toContain('href="chapter-001.xhtml#a-intro"');
    expect(pub.toc.map((p) => p.label)).toEqual(['Opening chapter', 'Closing']);
    expect(pub.toc[0]!.children?.map((p) => p.label)).toEqual(['Skipped level']);
    expect(pub.landmarks.find((l) => l.type === 'bodymatter')?.href).toBe('text/chapter-001.xhtml');
    expect(pub.accessibility.features).toEqual(expect.arrayContaining(['structuralNavigation', 'tableOfContents', 'printPageNumbers', 'alternativeText']));
    expect(all).toContain('lang="en-US" xml:lang="en-US"');
  });

  it('sets figures with alternative text and tables as tables', async () => {
    const { pub, files, all } = await render([layOut(`See :ref{id=f1} and :ref{id=t1}.\n\n${para}`, baseConfig, resources)]);
    expectSound(pub, files);
    expect(all).toMatch(/<figure id="res-f1"><img src="\.\.\/images\/[\w-]+\.png" alt="A red square on white"\/>/);
    // A figcaption is the first or last child: the note goes inside it, a
    // space after the caption's last word.
    expect(all).toMatch(/<figcaption>.*<span class="pt-label">Figure\s1\.<\/span>.*A square\. <span class="pt-note">Drawn for the test\.<\/span><\/figcaption><\/figure>/);
    expect(all).toMatch(/<table id="res-t1">\n<caption[^>]*>.*Sizes\.<\/caption>/);
    expect(all).toContain('<thead>\n<tr><th scope="col">Size</th><th scope="col">Width</th><th scope="col">Note</th></tr>\n</thead>');
    expect(all).toContain('<td><strong>tight</strong></td>');
    expect(all).toContain('<td colspan="2">Both</td><td>merged</td>');
    expect(pub.items.some((i) => i.href.startsWith('images/') && i.mediaType === 'image/png')).toBe(true);
  });

  it('nests lists, groups quotations and boxes, links footnotes both ways', async () => {
    const md = [
      'A claim.[^n] More text.',
      '',
      '[^n]: The *note* itself.',
      '',
      '- First item',
      '  - Nested item',
      '    1. Deep one',
      '- Second item',
      '',
      '> Quoted one.',
      '',
      '> Quoted two.',
      '',
      ':::callout{type="note"}',
      'Inside the box.',
      '',
      '- a listed point',
      ':::',
    ].join('\n');
    const { pub, files, all } = await render([layOut(md)]);
    expectSound(pub, files);
    expect(all).toMatch(/<ul>\n<li><span class="pt-lbl">[^<]+<\/span> First item\n<ul>\n<li><span class="pt-lbl">[^<]+<\/span> Nested item\n<ol>\n<li><span class="pt-lbl">1\.<\/span> Deep one<\/li>\n<\/ol>\n<\/li>\n<\/ul>\n<\/li>\n<li><span class="pt-lbl">[^<]+<\/span> Second item<\/li>\n<\/ul>/);
    expect(all).toMatch(/<blockquote>\n<p>Quoted one\.<\/p>\n<p>Quoted two\.<\/p>\n<\/blockquote>/);
    expect(all).toMatch(/<aside class="pt-callout pt-callout-note">[\s\S]*Inside the box\.[\s\S]*a listed point[\s\S]*<\/aside>/);
    expect(all).toContain('<a epub:type="noteref" role="doc-noteref" class="pt-noteref" href="#fn-n" id="fnref-n">');
    expect(all).toMatch(/<aside epub:type="footnote" role="doc-footnote" id="fn-n" class="pt-footnote"><p>.*The <em>note<\/em> itself\. <a href="#fnref-n" role="doc-backlink"/);
    // The note left the flow: its text is read once, in the notes.
    expect(all.match(/itself/g)).toHaveLength(1);
    // Hanging list markers float out of the line box so justified list items do not
    // stretch the space after `.pt-lbl` (#2372).
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toMatch(/li > \.pt-lbl:first-child \{[^}]*float: left;[^}]*box-sizing: border-box;/);
    expect(css).toMatch(/\[dir="rtl"\] li > \.pt-lbl:first-child/);
    expect(css).toMatch(/nav\.pt-toc li > \.pt-lbl:first-child \{[^}]*float: none;/);
  });

  it('drops QR print-height spacer lines from link-note footnotes (#2268)', async () => {
    const md = 'See [the catalogue](https://www.metmuseum.org/art/collection/search/436616) for details.';
    const cfg: PostextConfig = {
      ...baseConfig,
      links: { print: 'notes', show: 'both', urlDisplay: 'short', qr: { size: { value: 16, unit: 'mm' } } },
    };
    const { pub, files, all } = await render([layOut(md, cfg)]);
    expectSound(pub, files);
    const aside = all.match(/<aside epub:type="footnote"[^>]*>[\s\S]*?<\/aside>/)?.[0] ?? '';
    expect(aside).toContain('metmuseum.org/art/collection/search/436616');
    expect(aside).not.toContain('<br/>');
  });

  it('sets formulas as labelled SVG, each with ids of its own', async () => {
    await initMathEngine();
    const md = ['Inline $\\vec{F}=m\\vec{a}$ and again $\\vec{F}=m\\vec{a}$.', '', '$$\\vec{F}=m\\vec{a}$$'].join('\n');
    const { pub, files, all } = await render([layOut(md)]);
    expectSound(pub, files);
    // The drawing for sight, its MathML beside it for screen readers (#1959).
    expect(all).toMatch(/<span class="pt-math"><svg xmlns="http:\/\/www\.w3\.org\/2000\/svg"[^>]* width="[\d.]+em"[^>]* aria-hidden="true"[\s\S]*?<\/span>&#x2060;\./);
    expect(all).toMatch(/<div class="pt-math-display"><svg [^>]*aria-hidden="true"[^>]*>[\s\S]*?<\/svg><span class="pt-sr"><math xmlns="http:\/\/www\.w3\.org\/1998\/Math\/MathML" display="block"/);
    expect(all).toContain('<annotation encoding="application/x-tex">\\vec{F}=m\\vec{a}</annotation>');
    expect(all).not.toContain('data-mml-node');
    expect(pub.accessibility.features).toEqual(expect.arrayContaining(['MathML', 'latex']));
    expect(pub.accessibility.features).not.toContain('describedMath');
    // Wide display formulas (such as numbered equations) scale to the reader viewport (#2218),
    // scrolling math/table boxes contain the hidden .pt-sr MathML (#2222), and inline math
    // keeps attached punctuation on the same line (#2366).
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toMatch(/\.pt-math-display svg\s*\{[^}]*max-width:\s*100%[^}]*height:\s*auto/);
    expect(css).toMatch(/\.pt-table\s*\{[^}]*position:\s*relative[^}]*overflow-x:\s*auto/);
    expect(css).toMatch(/\.pt-math\s*\{[^}]*position:\s*relative;[^}]*white-space:\s*nowrap/);
    expect(css).toMatch(/\.pt-sr\s*\{[^}]*position:\s*absolute[^}]*left:\s*0/);
  });

  it('sets formulas as labelled SVG alone with math.output.epub svg (#1959)', async () => {
    await initMathEngine();
    const md = 'Inline $\\vec{F}=m\\vec{a}$.';
    const { pub, files, all } = await render([layOut(md, { ...baseConfig, math: { output: { epub: 'svg' } } })]);
    expectSound(pub, files);
    expect(all).toMatch(/<span class="pt-math"><span role="math" aria-label="\\vec\{F\}=m\\vec\{a\}"><svg /);
    expect(all).not.toContain('<math ');
    expect(pub.accessibility.features).toContain('describedMath');
  });

  it('draws the box of a task item, named by the character it stands for (#765)', async () => {
    const md = ['- [ ] Buy the paper', '- [x] Set the type', '- A plain bullet'].join('\n');
    const { pub, files, all } = await render([layOut(md)]);
    expectSound(pub, files);
    const items = [...all.matchAll(/<li>(.*?)<\/li>/g)].map((m) => m[1]!);
    expect(items).toHaveLength(3);
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="0.6em" height="0.6em" aria-hidden="true" focusable="false">';
    expect(items[0]).toMatch(new RegExp(`^<span class="pt-lbl" role="img" aria-label="\u2610">${svg}<rect [^>]*/></svg></span> .*Buy the paper$`));
    expect(items[1]).toMatch(new RegExp(`^<span class="pt-lbl" role="img" aria-label="\u2611">${svg}<rect [^>]*/><path d="M22 52L42 72L78 28"[^>]*/></svg></span> `));
    expect(items[1]).toContain('Set the type');
    // A bullet is still text; neither box is.
    expect(items[2]).toMatch(/^<span class="pt-lbl">\u2022<\/span> A plain bullet$/);
    expect(all).not.toMatch(/>[\u2610\u2611]</);
    // A document that holds an SVG says so in the manifest.
    const chapter = pub.items.find((i) => i.mediaType === 'application/xhtml+xml' && String(i.data).includes('aria-label="\u2610"'))!;
    expect(buildOpf(pub)).toMatch(new RegExp(`<item id="${chapter.id}" [^>]*properties="svg"`));
    // The character of postext 1.28 stays a text label.
    const legacy = await render([layOut(md, { ...baseConfig, unorderedLists: { taskBox: 'character' } })]);
    expect(legacy.all).toMatch(/<li><span class="pt-lbl">\u2610<\/span> .*Buy the paper<\/li>/);
    expect(legacy.all).not.toContain('role="img" aria-label="\u2610"');
  });

  it('joins a paragraph of a box split across pages', async () => {
    const config = { ...baseConfig, page: { ...baseConfig.page, height: pt(260) }, calloutStyles: [{ id: 'note', keepTogether: false }] };
    const md = [para.repeat(3), '', ':::callout{type="note"}', para.repeat(10), '', 'Last words **in** **the** box.', ':::'].join('\n');
    const doc = layOut(md, config as typeof baseConfig);
    expect(doc.pages.flatMap((p) => p.columns.flatMap((c) => c.blocks)).filter((b) => b.type === 'callout').length).toBeGreaterThan(1);
    const { pub, files, all } = await render([doc]);
    expectSound(pub, files);
    const box = /<aside class="pt-callout pt-callout-note">[\s\S]*?<\/aside>/.exec(all)![0];
    expect(box.match(/<p>/g)).toHaveLength(2);
    expect(box).toContain('epub:type="pagebreak"');
    expect(box).toContain('<strong>in the</strong>');
    // About 2.5 s alone, but past 30 s on the CI runner while turbo runs
    // every package's tests at once.
  }, 90_000);

  it('links the rows of a printed contents to their headings, without page numbers', async () => {
    const md = ['# Contents', '', ':::toc', ':::', '', '# Alpha', '', para.repeat(10), '', '## Beta', '', para].join('\n');
    const { pub, files, all } = await render([layOut(md)]);
    expectSound(pub, files);
    const nav = /<nav id="toc-\d+" class="pt-toc" role="doc-toc">[\s\S]*?<\/nav>/.exec(all)![0];
    expect(nav).toMatch(/<a href="#h-\d+">Alpha<\/a>/);
    // Beta is a level the contents do not list.
    expect(nav).not.toContain('Beta');
    expect(nav.replace(/<span class="pt-lbl">\d+<\/span>/g, '')).not.toMatch(/>\s*\d+\s*</);
    expect(pub.landmarks.find((l) => l.type === 'toc')?.href).toMatch(/^text\/chapter-001\.xhtml#toc-\d+$/);
  });

  it('sets a list of figures and one of tables as navigation lists that lead to the figures (#1949)', async () => {
    const md = [
      '# Contents', '', ':::toc', '', '# Figures', '', ':::toc{of="figure"}', '', '# Tables', '', ':::toc{of="table"}', '',
      '# Alpha', '', 'See :ref{id="f1"} and :ref{id="t1"}.', '', para.repeat(6),
    ].join('\n');
    const { pub, files, all } = await render([layOut(md, baseConfig, resources)]);
    expectSound(pub, files);
    const loi = /<nav id="list-\d+" class="pt-toc pt-list" epub:type="loi">[\s\S]*?<\/nav>/.exec(all)![0];
    expect(loi).toMatch(/<a href="#res-f1">A square\.<\/a>/);
    const lot = /<nav id="list-\d+" class="pt-toc pt-list" epub:type="lot">[\s\S]*?<\/nav>/.exec(all)![0];
    expect(lot).toContain('Sizes.');
    // The contents is still the contents, and lists no figure.
    const toc = /<nav id="toc-\d+" class="pt-toc" role="doc-toc">[\s\S]*?<\/nav>/.exec(all)![0];
    expect(toc).not.toContain('A square');
    expect(pub.landmarks.map((l) => l.type)).toEqual(expect.arrayContaining(['toc', 'loi', 'lot']));
    expect(pub.lists?.map((l) => [l.type, l.items.map((i) => i.href.replace(/^.*#/, ''))])).toEqual([['loi', ['res-f1']], ['lot', [expect.stringMatching(/^res-t1/)]]]);
  });

  it('links index page numbers to the pages they name', async () => {
    const md = ['The :index[heart] pumps blood.', '', para.repeat(12), '', 'The pulse:index{term="Pulse"} is taken.', '', '# Index', '', ':::index'].join('\n');
    const { pub, files, all } = await render([layOut(md)]);
    expectSound(pub, files);
    expect(all).toMatch(/heart, <a class="pt-pageref" href="#page-\d+">\d+<\/a>/);
    expect(pub.landmarks.find((l) => l.type === 'index')).toBeDefined();
    expect(pub.accessibility.features).toContain('index');
  });

  it('sets each index entry as a paragraph classed by its depth', async () => {
    const md = [
      'The :index{term="valves!mitral"}mitral and :index{term="valves!aortic"}aortic valves close. The node:index{term="AV node" see="atrioventricular node"} fires.',
      '', para.repeat(6), '', '# Index', '', ':::index',
    ].join('\n');
    const { pub, files, all } = await render([layOut(md)]);
    expectSound(pub, files);
    // The head with no page of its own and its first sub-entry share a
    // block in print: two paragraphs here, not one broken by <br/>.
    expect(all).toMatch(/<p (?:id="b-\d+" )?class="pt-index-entry">valves<\/p>\n<p class="pt-index-entry pt-index-l1">aortic, <a class="pt-pageref"/);
    expect(all).toMatch(/<p class="pt-index-entry pt-index-l1">mitral, <a class="pt-pageref"/);
    // An entry with only a cross-reference is an index entry too.
    expect(all).toMatch(/<p (?:id="b-\d+" )?class="pt-index-entry">AV node\. <em>See<\/em> atrioventricular node<\/p>/);
    expect(all).not.toContain('<br/>');
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toMatch(/p\.pt-index-entry \{[^}]*padding-inline-start: 2em;\n {2}text-indent: -2em;/);
    expect(css).toContain('p.pt-index-l1 {\n  margin-inline-start: 1em;');
  });

  it('carries config.index and config.index.groups typography into the stylesheet (#2121)', async () => {
    const config = {
      ...baseConfig,
      index: {
        fontFamily: 'Georgia',
        fontSize: pt(9),
        lineHeight: pt(11.7),
        color: { hex: '#2a2a2a', model: 'hex' as const },
        entrySpacing: pt(2.25),
        groups: {
          fontFamily: 'Helvetica',
          fontSize: pt(10),
          fontWeight: 700,
          italic: true,
          color: { hex: '#9e1b32', model: 'hex' as const },
          marginTop: pt(12),
        },
      },
    };
    const md = 'The :index[heart] pumps.\n\n# Index\n\n:::index';
    const { pub } = await render([layOut(md, config)]);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toMatch(/p\.pt-index-group \{[^}]*font-family: "Helvetica",[^}]*font-weight: 700;[^}]*font-style: italic;[^}]*color: #9e1b32;[^}]*margin-block-start: 1\.2em;/);
    expect(css).toMatch(/p\.pt-index-entry \{[^}]*line-height: 1\.3;[^}]*color: #2a2a2a;[^}]*margin-block-start: 0\.25em;/);
    expect(css).toContain('p.pt-index-l1 {\n  margin-inline-start: 1em;\n  margin-block-start: 0;');
  });

  it('carries a heading\'s 行取り and 字下げ and a style\'s end indent into the stylesheet (#424)', async () => {
    const config = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, fontSize: pt(10), lineHeight: pt(17.5) },
      headings: { levels: [{ level: 2, fontSize: pt(14), lineHeight: pt(21), lineSpan: 3, indent: { value: 4, unit: 'em' as const } }] },
      paragraphStyles: [{ id: 'sign', textAlign: 'end' as const, endIndent: { value: 1, unit: 'em' as const } }],
    };
    const { pub } = await render([layOut('## 一\n\nText.\n\n:::paragraphs{style="sign"}\nK\n:::', config)]);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    // (3 × 17.5 − 21) / 2 = 15.75 px above and below a 14 px heading;
    // 4 body ems are 40 px, 2.857 of its own.
    expect(css).toMatch(/h2 \{[^}]*margin: 1\.125em 0;\n {2}margin-inline-start: 2\.857em;/);
    expect(css).toMatch(/p\.ps-sign[^{]*\{[^}]*margin-inline-end: 1em;/);
    // Nothing of it without the settings.
    const plain = (await render([layOut('## One\n\nText.')])).pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(plain).not.toContain('margin-inline-end');
    expect(plain).not.toMatch(/h2 \{[^}]*margin-inline-start/);
  });

  it('gives a part its own opener document', async () => {
    const docs = layOutBook([
      ':::part{number="I" title="Foundations"}\n:::\n\n# One\n\nText of one.',
      '# Two\n\nText of two.',
    ]);
    const { pub, files } = await render(docs);
    expectSound(pub, files);
    const names = [...files.keys()];
    expect(names[0]).toBe('text/part-001.xhtml');
    expect(files.get('text/part-001.xhtml')).toMatch(/<h1 id="part-\d+" class="pt-part-title">.*I<\/span> Foundations<\/h1>/);
    expect(files.get('text/part-001.xhtml')).toContain('epub:type="part" role="doc-part"');
    expect(pub.toc[0]!.label).toBe('I Foundations');
    expect(pub.toc[0]!.children?.map((c) => c.label)).toEqual(['One', 'Two']);
  });

  it('reads a float in the document of the text that cites it', async () => {
    const config = { ...baseConfig, parts: { page: false } };
    const md = [
      ':::part{number="I" title="First"}', ':::', '', `See :ref{id=f1}. ${para}`, '',
      ':::part{number="II" title="Second"}', ':::', '', para.repeat(3),
    ].join('\n');
    const { pub, files } = await render([layOut(md, config as typeof baseConfig, resources)]);
    expectSound(pub, files);
    expect([...files.keys()]).toEqual(['text/part-001.xhtml', 'text/chapter-001.xhtml', 'text/part-002.xhtml', 'text/chapter-001-2.xhtml']);
    expect(files.get('text/chapter-001.xhtml')).toContain('<figure id="res-f1">');
  });

  it('writes a cover first in the spine', async () => {
    const { pub, files } = await render([layOut('# Title\n\nText.')], { cover: { bytes: PNG, mediaType: 'image/png', alt: 'The cover' } });
    expectSound(pub, files);
    expect(pub.spine[0]!.idref).toBe('cover');
    expect(files.get('text/cover.xhtml')).toContain('<img role="doc-cover" src="../images/cover.png" alt="The cover"/>');
    expect(pub.items.find((i) => i.id === 'cover-image')?.properties).toEqual(['cover-image']);
    expect(pub.landmarks[0]).toEqual({ type: 'cover', label: 'Cover', href: 'text/cover.xhtml' });
  });

  it('marks Arabic documents right to left', async () => {
    const { files, pub } = await render([layOut('# عنوان\n\nنص عربي قصير.', { ...baseConfig, locale: 'ar' })], { metadata: { title: 'كتاب', language: 'ar' } });
    expectSound(pub, files);
    expect(files.get('text/chapter-001.xhtml')).toContain('lang="ar" xml:lang="ar" dir="rtl"');
  });

  it('sets vertical Chinese in a vertical stylesheet, pages right to left', async () => {
    const config = { ...baseConfig, locale: 'zh-Hans', layout: { writingMode: 'vertical-rl' as const }, page: { ...baseConfig.page, binding: 'right' as const } };
    const { pub, files } = await render([layOut('# 第一回\n\n天地玄黄，宇宙洪荒。日月盈昃，辰宿列张。'.repeat(3), config)], { metadata: { title: '千字文', language: 'zh-Hans' } });
    expectSound(pub, files);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toContain('writing-mode: vertical-rl');
    expect(pub.pageProgression).toBe('rtl');
    expect(files.get('text/chapter-001.xhtml')).toContain('天地玄黄，宇宙洪荒。');
  });

  it('derives the stylesheet from the configuration', async () => {
    const config = {
      ...baseConfig,
      bodyText: { fontFamily: 'Lora', fontSize: pt(10), lineHeight: pt(14), textAlign: 'justify' as const, firstLineIndent: { value: 1, unit: 'em' as const } },
    };
    const { pub } = await render([layOut('# Title\n\nText.', config)]);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toMatch(/body \{\n {2}font-family: "Lora", serif;\n {2}line-height: 1\.4;/);
    expect(css).toContain('text-align: justify');
    expect(css).toContain('hyphens: auto');
    expect(css).toMatch(/p \{\n {2}margin: 0;\n {2}text-indent: 1em;/);
    // No fixed widths: every size is relative.
    // No fixed widths: every size is relative (but the 1px box of a
    // heading kept for navigation alone).
    expect(css).not.toMatch(/(?<![-\w])(width|font-size|margin|padding)[^;{]*:\s*(?!1px)[\d.]+(px|pt|mm|cm|in)\b/);
  });

  it('sets a paragraph spacing given as a length in ems of the text (#1115)', async () => {
    const spaced = (paragraphSpacing: boolean | { value: number; unit: 'pt' }) => ({
      ...baseConfig,
      bodyText: { fontSize: pt(10), lineHeight: pt(14), firstLineIndent: { value: 1, unit: 'em' as const }, paragraphSpacing },
    });
    const cssOf = async (config: ReturnType<typeof spaced>) => {
      const { pub } = await render([layOut('Text.\n\nMore.', config)]);
      return pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    };
    expect(await cssOf(spaced(pt(4)))).toMatch(/p \{\n {2}margin: 0;\n {2}margin-block-end: 0\.4em;\n\}/);
    expect(await cssOf(spaced(true))).toMatch(/p \{\n {2}margin: 0;\n {2}margin-block-end: 1\.4em;\n\}/);
    expect(await cssOf(spaced(false))).toMatch(/p \{\n {2}margin: 0;\n {2}text-indent: 1em;\n\}/);
  });
});

/** A document as an older engine wrote it: no paragraph style ids,
 *  no index levels. */
function withoutHints(doc: VDTDocument): VDTDocument {
  const strip = (b: VDTBlock): VDTBlock => ({
    ...b,
    paragraphStyleId: undefined,
    indexLevel: undefined,
    lines: b.lines.map((l) => ({ ...l, indexLevel: undefined })),
  });
  return {
    ...doc,
    blocks: doc.blocks.map(strip),
    pages: doc.pages.map((p) => ({
      ...p,
      columns: p.columns.map((c) => ({ ...c, blocks: c.blocks.map(strip) })),
      ...(p.floats ? { floats: p.floats.map(strip) } : {}),
    })),
  };
}

describe('reflowable rendition: the engine names styles and index levels', () => {
  // Two styles in the body face and size: the face alone cannot tell them.
  const config = {
    ...baseConfig,
    paragraphStyles: [
      { id: 'lead', marginTop: pt(6) },
      { id: 'coda', marginBottom: pt(6) },
      { id: 'poem', fontSize: pt(11) },
    ],
  };
  const md = [
    ':::paragraphs{style="lead"}', 'A lead paragraph.', ':::', '',
    ':::paragraphs{style="coda"}', 'A closing paragraph.', ':::', '',
    ':::callout{type="note"}', ':::paragraphs{style="lead"}', 'A lead inside a box.', ':::', ':::', '',
    ':::verse{style="poem"}', 'One line || of verse', ':::', '',
    ':::verse{style="poem"}', 'A line of verse', '  set line by line', ':::',
  ].join('\n');

  it('classes paragraphs, boxed ones and poems by the style they were set in', async () => {
    const { pub, files, all } = await render([layOut(md, config)]);
    expectSound(pub, files);
    expect(all).toMatch(/<p class="ps-lead">(?:<span epub:type="pagebreak"[^>]*><\/span>)?A lead paragraph\.<\/p>/);
    expect(all).toContain('<p class="ps-coda">A closing paragraph.</p>');
    expect(all).toMatch(/<aside class="pt-callout pt-callout-note">\n<p class="ps-lead">A lead inside a box\.<\/p>/);
    expect(all).toMatch(/<div class="pt-verse ps-poem">/);
    expect(all).toMatch(/<div class="pt-stanza ps-poem">/);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toContain('p.ps-poem, div.pt-verse.ps-poem, div.pt-stanza.ps-poem {');
  });

  it('tells an older document\'s styles from their faces', async () => {
    const { all } = await render([withoutHints(layOut(md, config))]);
    // Same face: no class to give.
    expect(all).toMatch(/<p>(?:<span epub:type="pagebreak"[^>]*><\/span>)?A lead paragraph\.<\/p>/);
    expect(all).toMatch(/<div class="pt-verse">/);
    expect(all).toMatch(/<div class="pt-stanza">/);
  });

  it('nests index entries by the level the engine gives, not by their indent', async () => {
    const index = [
      'The :index{term="valves!mitral"}mitral and :index{term="valves!aortic"}aortic valves close.',
      '', para.repeat(6), '', '# Index', '', ':::index',
    ].join('\n');
    // Sub-entries set flush: their indent says nothing.
    const flush = { ...baseConfig, index: { indent: pt(0) } };
    const { pub, files, all } = await render([layOut(index, flush)]);
    expectSound(pub, files);
    expect(all).toMatch(/class="pt-index-entry">valves<\/p>\n<p class="pt-index-entry pt-index-l1">aortic, <a class="pt-pageref"/);
    expect(all).toMatch(/<p class="pt-index-entry pt-index-l1">mitral, /);
    const old = await render([withoutHints(layOut(index, flush))]);
    expect(old.all).toMatch(/<p class="pt-index-entry">mitral, /);
  });
});

describe('reflowable rendition: pull quotes', () => {
  const config = { ...baseConfig, calloutStyles: [{ id: 'pullquote', title: '“' }, { id: 'note' }] };

  it('hides a pull quote that repeats the text from assistive technology', async () => {
    const md = [
      'She put it plainly. “A person stood on the same jetty and looked at the same water,” she says.',
      '', ':::callout{type="pullquote"}', '*A person stood on the same jetty … the same water.*', ':::', '',
      ':::callout{type="pullquote"}', 'Words of its own, printed nowhere else.', ':::', '',
      ':::callout{type="note"}', 'She put it plainly.', ':::',
    ].join('\n');
    const { pub, files, all } = await render([layOut(md, config)]);
    expectSound(pub, files);
    expect(all).toMatch(/<aside class="pt-callout pt-callout-pullquote pt-pullquote" epub:type="pullquote" role="doc-pullquote" aria-hidden="true">\n(?:<p class="pt-callout-title">“<\/p>\n)<p><em>A person stood/);
    // A pull quote with words of its own is read.
    expect(all).toMatch(/<aside class="pt-callout pt-callout-pullquote pt-pullquote" epub:type="pullquote">\n(?:<p class="pt-callout-title">“<\/p>\n)<p>Words of its own/);
    // Too short to be told from a coincidence: a box like any other.
    expect(all).toMatch(/<aside class="pt-callout pt-callout-note">\n<p>She put it plainly\.<\/p>/);
  });
});

describe('reflowable rendition: stylesheets per chapter and part', () => {
  const band = { hex: '#9bcdbf', model: 'hex' as const, paletteId: 'band' };
  const config = {
    ...baseConfig,
    colorPalette: [{ id: 'band', name: 'Band', value: { hex: '#9bcdbf', model: 'hex' as const } }],
    bodyText: { boldColor: band },
    headings: { levels: [{ level: 2, color: band }] },
  };
  const sheetOf = (pub: EpubPublication, href: string) => pub.items.find((i) => i.href === href)?.data as string | undefined;

  it('recolours the documents of a part with the palette it sets, in a stylesheet of their own', async () => {
    const docs = layOutBook([
      '# Zero\n\nSome **bold** words.\n\n## Before\n\nText.',
      ':::part{number="II" title="Two" palette="band=#f6c297"}\n:::\n\n# One\n\nMore **bold** words.\n\n## After\n\nText.',
      '# Two\n\nStill in part two.',
    ], config);
    const { pub, files } = await render(docs);
    expectSound(pub, files);
    expect(sheetOf(pub, 'styles/book.css')).toMatch(/strong, b \{[^}]*color: #9bcdbf;/);
    const own = sheetOf(pub, 'styles/book-2.css')!;
    expect(own).toMatch(/^@charset "UTF-8";\n/);
    expect(own).toContain('strong, b {\n  color: #f6c297;\n}');
    expect(own).toContain('h2 {\n  color: #f6c297;\n}');
    // Only what the palette changes.
    expect(own).not.toContain('font-size');
    const links = (href: string) => [...files.get(href)!.matchAll(/<link rel="stylesheet" type="text\/css" href="([^"]+)"\/>/g)].map((m) => m[1]);
    expect(links('text/chapter-001.xhtml')).toEqual(['../styles/book.css']);
    // The part opener, the chapter after it and the next chapter of the part.
    const recoloured = [...files.keys()].filter((href) => links(href).includes('../styles/book-2.css'));
    expect(recoloured).toEqual(['text/part-001.xhtml', 'text/chapter-002.xhtml', 'text/chapter-003.xhtml']);
    expect(pub.items.filter((i) => i.mediaType === 'text/css')).toHaveLength(2);
  });

  it('writes what a chapter configured otherwise changes, and drops what it leaves out', async () => {
    const first = { ...baseConfig, headingStyles: [{ id: 'plate', fontSize: pt(20), italic: true }] };
    const second = { ...baseConfig, headingStyles: [{ id: 'plate', fontSize: pt(14) }] };
    const docs = [
      layOut('# One {style="plate"}\n\nText.', first),
      layOut('# Two {style="plate"}\n\nText.', second),
      layOut('# Three {style="plate"}\n\nText.', first),
    ];
    const { pub, files } = await render(docs);
    expectSound(pub, files);
    const own = sheetOf(pub, 'styles/book-2.css')!;
    expect(own).toMatch(/\.hs-plate \{\n {2}font-size: [\d.]+em;\n {2}font-style: unset;\n\}/);
    expect(files.get('text/chapter-002.xhtml')).toContain('href="../styles/book-2.css"');
    expect(files.get('text/chapter-003.xhtml')).not.toContain('book-2.css');
  });
});

describe('reflowable rendition: Japanese note markers (JLReq §4.2.3)', () => {
  const md = '先生[^a]と呼んでいた。\n\n[^a]: 注の本文。';

  it('sets a side marker in a box of no advance over the text, linked to its note', async () => {
    const doc = layOut(md, { ...baseConfig, locale: 'ja', footnotes: { placement: 'column', markerPosition: 'side' } });
    const { pub, files, all } = await render([doc]);
    expectSound(pub, files);
    expect(all).toMatch(/<a epub:type="noteref"[^>]*><span class="pt-note-side"><span>1<\/span><\/span><\/a>/);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toMatch(/\.pt-note-side \{[^}]*inline-size: 0;[^}]*font-size: 0\.6em;/);
    expect(css).not.toContain('.pt-note-right');
  });

  it('sets a right marker of a vertical book reduced against the line\'s right side', async () => {
    const doc = layOut(md, { ...baseConfig, locale: 'ja', layout: { writingMode: 'vertical-rl' }, footnotes: { placement: 'column' } });
    const { pub, all } = await render([doc]);
    // The digit stands upright in its own cell (automatic tate-chū-yoko, #428).
    expect(all).toMatch(/<a epub:type="noteref"[^>]*><span class="pt-note-right">（<\/span><span class="pt-note-right"><span class="pt-tcy">1<\/span><\/span><span class="pt-note-right">）<\/span><\/a>/);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toMatch(/\.pt-note-right \{[^}]*font-size: 0\.7em;/);
  });

  it('writes no marker rule for other books', async () => {
    const { pub } = await render([layOut(`${para}[^a]\n\n[^a]: Note.`)]);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).not.toContain('pt-note-');
  });
});

describe('reflowable rendition: verse line by line (#620)', () => {
  const poem = [
    'Before the poem.', '',
    ':::verse{align=start}',
    'Whose woods these are I think I know.',
    '  His house is in the village though; and this line runs on past the measure of the page, so it turns over',
    '',
    'He will not see me stopping here',
    ':::', '',
    'After the poem.',
  ].join('\n');

  it('writes a stanza an element, a line of verse a block that hangs its turnovers', async () => {
    const { pub, files, all } = await render([layOut(poem, baseConfig)]);
    expectSound(pub, files);
    const stanzas = all.match(/<div class="pt-stanza">[\s\S]*?<\/div>/g) ?? [];
    expect(stanzas).toHaveLength(2);
    const lines = stanzas[0]!.match(/<span class="pt-verse-line" style="([^"]*)">([\s\S]*?)<\/span>/g) ?? [];
    expect(lines).toHaveLength(2);
    // The indented line: its own indent plus the hang, the hang taken back.
    const [, style, text] = /style="([^"]*)">([\s\S]*?)<\/span>$/.exec(lines[1]!)!;
    const [pad, hang] = /padding-inline-start: ([\d.]+)em; text-indent: -([\d.]+)em/.exec(style!)!.slice(1).map(Number);
    expect(hang).toBeGreaterThan(0);
    expect(pad! - hang!).toBeCloseTo(1, 2);
    // The line and its turnover read as one line.
    expect(textOfMarkup(text!)).toContain('His house is in the village though; and this line runs on past the measure of the page, so it turns over');
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toContain('.pt-verse-line {');
    expect(css).toContain('.pt-stanza {');
  });

  it('leaves the bracket of a turnover set flush right out', async () => {
    const md = poem.replace('{align=start}', '{align=start turnover=right}');
    const { all } = await render([layOut(md, baseConfig)]);
    const stanza = (all.match(/<div class="pt-stanza">[\s\S]*?<\/div>/) ?? [''])[0]!;
    expect(stanza).not.toContain('[');
  });
});

describe('reflowable rendition: line numbers of verse (#621)', () => {
  const poem = [':::verse{align=start}', ...Array.from({ length: 12 }, (_, i) => `Line ${i + 1} of the poem`), ':::'].join('\n');

  it('writes every Nth line\'s number in the margin, hidden from assistive technology', async () => {
    const { pub, files, all } = await render([layOut(poem, { ...baseConfig, lineNumbers: { enabled: true } })]);
    expectSound(pub, files);
    const numbers = [...all.matchAll(/<span class="pt-line-number" aria-hidden="true">([^<]*)<\/span>Line (\d+)/g)].map((m) => [m[1], m[2]]);
    expect(numbers).toEqual([['5', '5'], ['10', '10']]);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toContain('.pt-line-number {');
  });

  it('writes none without line numbers', async () => {
    const { pub, all } = await render([layOut(poem, baseConfig)]);
    expect(all).not.toContain('pt-line-number');
    expect(pub.items.find((i) => i.href === 'styles/book.css')!.data as string).not.toContain('.pt-line-number');
  });

  it('pads only numbered stanzas and applies lineNumbers typography and dark-callout verse contrast (#2323)', async () => {
    const md = [
      poem, '',
      ':::callout{type="finale"}',
      ':::verse{style="shout" align=start}',
      'First step',
      '+ second step',
      ':::',
      ':::',
    ].join('\n');
    const cfg = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, color: { hex: '#171412', model: 'hex' as const } },
      lineNumbers: { enabled: true, interval: 5, fontWeight: 900, color: { hex: '#c9281b', model: 'hex' as const } },
      paragraphStyles: [{ id: 'shout', color: { hex: '#f0e7d6', model: 'hex' as const }, fontWeight: 900 }],
      calloutStyles: [{ id: 'finale', backgroundEnabled: true, background: { hex: '#c9281b', model: 'hex' as const } }],
    };
    const { pub, files, all } = await render([layOut(md, cfg)]);
    expectSound(pub, files);
    expect(all).toContain('class="pt-stanza pt-stanza-numbered"');
    expect(all).toContain('class="pt-stanza ps-shout"');
    expect(all).not.toContain('pt-stanza-numbered ps-shout');
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toContain('.pt-stanza-numbered {\n  padding-left: 3em;\n}');
    expect(css).toMatch(/\.pt-line-number \{[^}]*font-weight: 900;[^}]*color: #c9281b;/);
    expect(css).toMatch(/aside\.pt-callout-finale div\.pt-verse\.ps-shout, aside\.pt-callout-finale div\.pt-stanza\.ps-shout \{[^}]*color: #f0e7d6;/);
  });
});

describe('reflowable rendition: hanging paragraph styles (#620)', () => {
  it('hangs the turnovers of a style, its first line at the indent it sets itself', async () => {
    const em = (value: number) => ({ value, unit: 'em' as const });
    const config = { ...baseConfig, paragraphStyles: [{ id: 'bib', hangingIndent: em(2) }, { id: 'pair', firstLineIndent: em(1), hangingIndent: em(3) }] };
    const md = [':::paragraphs{style="bib"}', 'An entry.', ':::', '', ':::paragraphs{style="pair"}', 'A line.', ':::'].join('\n');
    const { pub } = await render([layOut(md, config)]);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toMatch(/p\.ps-bib \{\n {2}padding-inline-start: 2em;\n {2}text-indent: -2em;\n\}/);
    expect(css).toMatch(/p\.ps-pair \{\n {2}padding-inline-start: 3em;\n {2}text-indent: -2em;\n\}/);
  });
});

describe('reflowable rendition: hanging boxes (#1451)', () => {
  it('hangs the paragraphs of a box whose body sets a hanging indent', async () => {
    const em = (value: number) => ({ value, unit: 'em' as const });
    const config = {
      ...baseConfig,
      calloutStyles: [
        { id: 'hang', body: { hangingIndent: em(2) } },
        { id: 'pair', body: { firstLineIndent: em(1), hangingIndent: em(3) } },
        { id: 'flag', body: { firstLineIndent: em(1.5), hangingIndent: true } },
        { id: 'flat', body: { firstLineIndent: em(1) } },
      ],
    };
    const md = ['hang', 'pair', 'flag', 'flat'].map((t) => [`:::callout{type="${t}"}`, 'A note.', ':::', ''].join('\n')).join('\n');
    const { pub } = await render([layOut(md, config)]);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toMatch(/aside\.pt-callout-hang p \{\n {2}padding-inline-start: 2em;\n {2}text-indent: -2em;/);
    expect(css).toMatch(/aside\.pt-callout-pair p \{\n {2}padding-inline-start: 3em;\n {2}text-indent: -2em;/);
    expect(css).toMatch(/aside\.pt-callout-flag p \{\n {2}padding-inline-start: 1\.5em;\n {2}text-indent: -1\.5em;/);
    expect(css).toMatch(/aside\.pt-callout-flat p \{\n {2}text-indent: 1em;/);
  });
});

describe('reflowable rendition: tracked paragraph styles (#907)', () => {
  it('writes a style\'s letter-spacing in its own ems, ligatures kept', async () => {
    const em = (value: number) => ({ value, unit: 'em' as const });
    const config = { ...baseConfig, paragraphStyles: [{ id: 'title', letterSpacing: em(0.015), textTransform: 'uppercase' as const }, { id: 'plain' }] };
    const md = [':::paragraphs{style="title"}', 'Page title', ':::', '', ':::paragraphs{style="plain"}', 'A line.', ':::'].join('\n');
    const { pub } = await render([layOut(md, config)]);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toMatch(/p\.ps-title[^{]*\{[^}]*letter-spacing: 0\.015em;\n {2}font-feature-settings: 'liga' 1, 'clig' 1;/);
    expect(css).not.toMatch(/p\.ps-plain[^{]*\{[^}]*letter-spacing/);
  });
});

describe('reflowable rendition: tab stops (#622)', () => {
  const config = { ...baseConfig, bodyText: { ...baseConfig.bodyText, tabStops: [{ position: 'end' as const, align: 'end' as const, leader: '.' }] } };

  it('writes a line holding tabs as a row of its parts, the leader a border hidden from assistive technology', async () => {
    const md = ['Soup of the day\t8.50', '', 'Roast lamb\t21.00', '', para].join('\n');
    const { pub, files, all } = await render([layOut(md, config)]);
    expectSound(pub, files);
    expect(all).toContain('<p><span class="pt-tab-row"><span class="pt-tab-part">Roast lamb</span><span class="pt-tab-fill pt-leader-dots" aria-hidden="true"></span><span class="pt-tab-part">21.00</span></span></p>');
    expect(all).not.toMatch(/\.\.\./);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toContain('.pt-tab-row {');
    expect(css).toContain('.pt-leader-dots {');
  });

  it('keeps a start stop\'s part at its printed width, the rest of the row after it', async () => {
    const start = { ...baseConfig, bodyText: { ...baseConfig.bodyText, tabStops: [{ position: { value: 3, unit: 'em' as const } }] } };
    const { all } = await render([layOut('Q1\tThe question that follows the number.', start)]);
    expect(all).toMatch(/<span class="pt-tab-part" style="min-width:[\d.]+em">(?:<span epub:type="pagebreak"[^>]*><\/span>)?Q1<\/span><span class="pt-tab-gap" aria-hidden="true"><\/span><span class="pt-tab-part pt-tab-rest">The question/);
  });

  it.each(['Azúcar :tab EUR :tab 13,75', 'Sal :tab kg :tab 2,10'])('counts a right stop once in %s (#2525)', async text => {
    const end = { ...baseConfig, bodyText: { ...baseConfig.bodyText, tabStops: [
      { position: { value: 10, unit: 'em' as const }, align: 'end' as const },
      { position: { value: 17, unit: 'em' as const }, align: 'decimal' as const, leader: '.' },
    ] } };
    const { pub, files, all } = await render([layOut(text, end)]);
    expectSound(pub, files);
    expect(all).toMatch(/<span class="pt-tab-part" style="width:[\d.]+em;min-width:0;overflow-wrap:anywhere">/);
    expect(all).toMatch(/<span class="pt-tab-part pt-tab-end">(?:EUR|kg)<\/span>/);
    expect(all).toContain('<span class="pt-tab-fill pt-leader-dots" aria-hidden="true"></span>');
  });

  it('keeps the first page marker inside a leading end column (#2525)', async () => {
    const cfg = { ...baseConfig, bodyText: { ...baseConfig.bodyText, tabStops: [
      { position: { value: 5, unit: 'em' as const }, align: 'end' as const },
      { position: { value: 7, unit: 'em' as const } },
    ] } };
    const { pub, files, all } = await render([layOut(':tab Act I :tab The house', cfg)]);
    expectSound(pub, files);
    expect(all).toMatch(/<span class="pt-tab-part pt-tab-end" style="min-width:5em"><span epub:type="pagebreak"[^>]+><\/span>Act I<\/span>/);
    expect(all).toContain('<span class="pt-tab-part pt-tab-rest">The house</span>');
  });

  it('writes no tab rules for a book without tabs', async () => {
    const { pub } = await render([layOut(para, baseConfig)]);
    expect(pub.items.find((i) => i.href === 'styles/book.css')!.data as string).not.toContain('.pt-tab-row');
  });
});

describe('reflowable rendition: drop caps (#623)', () => {
  const config = { ...baseConfig, headings: { levels: [{ level: 1, dropCap: { lines: 3 } }] } };

  it('writes the initial in a floated span right before the rest of its word', async () => {
    const md = ['# One', '', `Long before ${para}${para}`, '', para].join('\n');
    const { pub, files, all } = await render([layOut(md, config)]);
    expectSound(pub, files);
    expect(all).toMatch(/<p class="pt-has-dropcap">(?:<span epub:type="pagebreak"[^>]*><\/span>)?<span class="pt-dropcap pt-dropcap-3-3" style="[^"]*">L<\/span>ong before/);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toContain('.pt-dropcap {');
    expect(css).toContain('float: left;');
    expect(css).toContain('.pt-dropcap-3-3 {\n  font-size: 3.75em;');
    expect(css).not.toContain('initial-letter:');
    expect(css).toContain('.pt-has-dropcap {');
  });

  it.each(['A small child', '«Inside the cover', '«“Inside the cover', 'Álvaro starts here'])('preserves %s as running text (#2510)', async (text) => {
    const cfg = { ...baseConfig, headings: { levels: [{ level: 1, dropCap: { lines: 3, punctuation: 'text' as const } }] } };
    const { pub, files, all } = await render([layOut(`# One\n\n${text} ${para}`, cfg)]);
    expectSound(pub, files);
    expect(all).toContain('pt-dropcap-3-3');
    expect(Array.from(files.values(), xmlText).join('\n')).toContain(text);
  });

  it.each(['[Long](https://example.org/river)', '[L](https://example.org/river)ong'])('retains the complete link in %s (#2510)', async (word) => {
    const { pub, files, all } = await render([layOut(`# One\n\n${word} before ${para}`, config)]);
    expectSound(pub, files);
    const text = [...all.matchAll(/<a [^>]*href="https:\/\/example\.org\/river"[^>]*>(.*?)<\/a>/gs)]
      .map(m => xmlText(m[0])).join('');
    expect(text).toBe(word.slice(1, word.indexOf(']')));
  });

  it('writes no drop cap rules for a book without drop caps', async () => {
    const { pub } = await render([layOut(para, baseConfig)]);
    expect(pub.items.find((i) => i.href === 'styles/book.css')!.data as string).not.toContain('pt-dropcap');
  });
});

describe('reflowable rendition: text wrap (#627)', () => {
  const config = { ...baseConfig, layout: { layoutType: 'single' as const } };
  const wrapped: Resource[] = [{ ...resources[0]!, placement: { position: 'here', wrap: 'right', width: 0.4 } }];

  it('floats a wrapped figure and a wrapped box to their sides, and clears headings', async () => {
    const md = [para, '', '::resource{id="f1"}', '', `${para}${para}${para}`, '', ':::callout{wrap="left" width=0.35}', 'Sow thinly.', ':::', '', `${para}${para}`, '', '## Next', '', para].join('\n');
    const doc = layOut(md, config, wrapped);
    expect(doc.pages[0]!.columns[0]!.exclusions?.length).toBe(2);
    const { pub, files, all } = await render([doc]);
    expectSound(pub, files);
    expect(all).toMatch(/<figure id="[^"]+" class="pt-wrap pt-wrap-right" style="width:40%;margin-left:[\d.]+%">/);
    expect(all).toMatch(/<aside class="pt-callout[^"]* pt-wrap pt-wrap-left" style="width:35%;margin-right:[\d.]+%">/);
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toContain('.pt-wrap-right {');
    expect(css).toMatch(/h1, h2, h3, h4, h5, h6, [^{]*\.pt-table[^{]*\{[^}]*clear: both/);
  });

  it('floats to the sheet\'s side in a right-to-left book', async () => {
    const arabic = 'كان الكتاب على الطاولة وكان القارئ يقرأ بصوت هادئ في الغرفة الكبيرة. '.repeat(6);
    const doc = layOut(['::resource{id="f1"}', '', arabic].join('\n'), { ...config, locale: 'ar', direction: 'rtl' }, [{ ...resources[0]!, placement: { position: 'here', wrap: 'start', width: 0.4 } }]);
    const { all } = await render([doc]);
    expect(all).toContain('class="pt-wrap pt-wrap-right"');
  });

  it('writes no wrap rules for a book without wraps', async () => {
    const { pub } = await render([layOut(para, baseConfig)]);
    expect(pub.items.find((i) => i.href === 'styles/book.css')!.data as string).not.toContain('pt-wrap');
  });
});

describe('reflowable rendition: code callouts (#2010)', () => {
  const md = ['```js {#lst:run callouts}', 'const a = 1; // <1>', 'run(a); // <2>', '```', '', '1. Declares it.', '2. Runs it.', '', 'See :conum[2] above. ' + para].join('\n');

  it('ends marked lines with hidden glyphs, styles list markers and inline :conum chips (#2396)', async () => {
    const { pub, files, all } = await render([layOut(md, baseConfig)]);
    expectSound(pub, files);
    expect(all).toContain('<span class="pt-conum" aria-hidden="true"><span class="pt-conum-p">(</span>1<span class="pt-conum-p">)</span></span>');
    expect(all).not.toContain('// &lt;1&gt;');
    expect(all).toMatch(/class="pt-lbl pt-conum"/);
    expect(all).toContain('pt-chip-__postext-conum');
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toContain('.pt-conum');
    expect(css).toMatch(/ol > li > \.pt-lbl\.pt-conum:first-child[^{]*\{[^}]*color: #ffffff;/);
    expect(css).toMatch(/\.pt-chip-__postext-conum \{[^}]*background-color:[^;]+;[^}]*border-radius: 0\.65em;/);
    expect(css).toMatch(/a\.pt-ref \.pt-chip-__postext-conum, a\.pt-ref \.pt-chip-__postext-conum strong \{\n {2}color: #ffffff;\n\}/);
  });

  it('scopes tight inter-callout spacing to same-line multiples so unhighlighted lines keep their leading gap (#2398)', async () => {
    const toml = [
      '```toml {callouts}',
      'listen = "127.0.0.1:7400" # <1>',
      'backoff = { base = "2s", max = "10m" } # <2> <3>',
      'workers = 1 # <4>',
      '```', '', '1. First.', '2. Second.', '3. Third.', '4. Fourth.',
    ].join('\n');
    const { pub, files, all } = await render([layOut(toml, baseConfig)]);
    expectSound(pub, files);
    expect(all).toContain('listen = "127.0.0.1:7400"<span class="pt-conum" aria-hidden="true"><span class="pt-conum-p">(</span>1<span class="pt-conum-p">)</span></span>');
    expect(all).toContain('<span class="pt-conum" aria-hidden="true"><span class="pt-conum-p">(</span>2<span class="pt-conum-p">)</span></span><span class="pt-conum pt-conum-next" aria-hidden="true"><span class="pt-conum-p">(</span>3<span class="pt-conum-p">)</span></span>');
    expect(all).toContain('workers = 1<span class="pt-conum" aria-hidden="true"><span class="pt-conum-p">(</span>4<span class="pt-conum-p">)</span></span>');
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toContain('.pt-conum.pt-conum-next');
    expect(css).not.toContain('.pt-conum + .pt-conum');
  });
});

describe('reflowable rendition: code listings (#624)', () => {
  const md = [
    'A listing:', '',
    '```js {title="app.js" lineNumbers highlight="2"}',
    'function f(a) {',
    '\treturn a < 1 ? "x" : 2; // note',
    '}',
    '```', '', para,
  ].join('\n');

  it('writes the listing in its box as <pre><code>, its tokens coloured, its numbers hidden', async () => {
    const { pub, files, all } = await render([layOut(md, baseConfig)]);
    expectSound(pub, files);
    expect(all).toContain('<div class="pt-code-box">');
    expect(all).toContain('<p class="pt-code-title">app.js</p>');
    expect(all).toMatch(/<pre class="pt-code" dir="ltr"><code class="language-js">/);
    expect(all).toContain('<span class="pt-code-num" aria-hidden="true">1</span><span style="color:#8b2c8f">function</span>');
    expect(all).toMatch(/<mark class="pt-code-hl">\t<span style="color:#8b2c8f">return<\/span> a &lt; <span style="color:#985f00">1<\/span>/);
    expect(all).toContain('<span style="color:#7a7f87;font-style:italic">// note</span>');
    // The source text, line by line, once the markup is gone.
    const code = textOfMarkup(/<code class="language-js">([\s\S]*?)<\/code>/.exec(all)![1]!
      .replace(/<span class="pt-code-num"[^>]*>[^<]*<\/span>/g, '')).replace(/&lt;/g, '<').replace(/&quot;/g, '"').replace(/&amp;/g, '&');
    expect(code).toBe('function f(a) {\n\treturn a < 1 ? "x" : 2; // note\n}');
    const css = pub.items.find((i) => i.href === 'styles/book.css')!.data as string;
    expect(css).toContain('pre.pt-code {');
    expect(css).toContain('tab-size: 4;');
    expect(css).toContain('.pt-code-box {');
  });

  it('joins a line the print turned over', async () => {
    const long = `const s = "${'a'.repeat(120)}";`;
    const { all } = await render([layOut(['```js', long, '```'].join('\n'), baseConfig)]);
    const code = textOfMarkup(/<code class="language-js">([\s\S]*?)<\/code>/.exec(all)![1]!).replace(/&quot;/g, '"');
    expect(code).toBe(long);
  });

  it('writes no code rules for a book without code', async () => {
    const { pub } = await render([layOut(para, baseConfig)]);
    expect(pub.items.find((i) => i.href === 'styles/book.css')!.data as string).not.toContain('pt-code');
  });
});

describe('reflowable rendition: :::columns in the running text (#634)', () => {
  it('writes a group as a plain block of its paragraphs, in reading order, joined across its cuts', async () => {
    const items = Array.from({ length: 40 }, (_, i) => `Item ${i} has a few words so that it takes a few lines in a narrow column.`);
    const md = ['Before the group.', '', ':::columns{count=3}', items.join('\n\n'), ':::', '', 'After the group.'].join('\n');
    const { pub, files, all } = await render([layOut(md, baseConfig)]);
    expectSound(pub, files);
    expect(all).toContain('<div class="pt-columns">');
    expect(all).not.toContain('<aside');
    const found = [...all.matchAll(/<p[^>]*>Item (\d+) /g)].map((m) => Number(m[1]));
    expect(found).toEqual(Array.from({ length: 40 }, (_, i) => i));
  });
});

describe('a cropped picture (Resource.crop)', () => {
  it('shows only its crop, at the crop’s ratio, at any width', async () => {
    const cropped: Resource[] = [{ ...resources[0]!, crop: { x: 0.25, y: 0.1, width: 0.5, height: 0.6 } }];
    const { pub, files, all } = await render([layOut(`See :ref{id=f1}.\n\n${para}`, baseConfig, cropped)]);
    expectSound(pub, files);
    // A box as tall as the crop (0.6 × 300 over 0.5 × 400 = 90 % of its
    // width), and the picture twice the box wide, moved up and left.
    expect(all).toContain('class="pt-crop"');
    expect(all).toContain('padding-top:90%');
    expect(all).toContain('width:200%;left:-50%;top:-16.6667%');
  });

  it('leaves an uncropped picture a plain image', async () => {
    const { all } = await render([layOut(`See :ref{id=f1}.\n\n${para}`, baseConfig, resources)]);
    expect(all).not.toContain('pt-crop');
  });

  const crop = { x: 0.25, y: 0.1, width: 0.5, height: 0.6 };
  const poster = { fileId: 'f1.png', format: 'png', width: 400, height: 300 };
  const video = (id: string, v: NonNullable<Resource['video']>, cropped: boolean): Resource => ({
    id, typeId: 'video', kind: 'video', caption: 'A film.', altText: 'A film', createdAt: 0, updatedAt: 0, video: v, ...(cropped ? { crop } : {}),
  } as Resource);

  it('crops a video’s poster, and the film played in its frame', async () => {
    const vids = (cropped: boolean) => [
      video('talk', { source: 'youtube', url: 'https://youtu.be/dQw4w9WgXcQ', poster }, cropped),
      video('remote', { source: 'file', url: 'https://cdn.example.org/keeper.mp4', poster }, cropped),
    ];
    const md = `See :ref{id=talk} and :ref{id=remote}.\n\n${para}`;
    const { pub, files, all } = await render([layOut(md, baseConfig, vids(true))]);
    expectSound(pub, files);
    // The YouTube poster, an image in the crop's box.
    expect(all).toMatch(/<span class="pt-crop" style="[^"]*padding-top:90%"><img [^>]*f1\.png[^>]*style="[^"]*width:200%;left:-50%;top:-16\.6667%"/);
    // The file plays in the same frame.
    expect(all).toMatch(/<span class="pt-crop" style="[^"]*padding-top:90%"><video [^>]*keeper\.mp4[^>]*style="[^"]*width:200%;left:-50%/);
    const plain = (await render([layOut(md, baseConfig, vids(false))])).all;
    expect(plain).not.toContain('pt-crop');
    expect(plain).toMatch(/<video src="https:\/\/cdn\.example\.org\/keeper\.mp4"[^>]*>/);
  });

  it('crops a table cell’s picture in a box at the crop’s ratio, at its share of the cell', async () => {
    const withCell = (cropped: boolean): Resource[] => [
      { ...resources[0]!, ...(cropped ? { crop } : {}) },
      { id: 't2', typeId: 'table', kind: 'table', caption: 'Pictures.', createdAt: 0, updatedAt: 0,
        table: { model: { headerRowCount: 1, rows: [[{ content: 'Picture' }], [{ content: '', image: { resourceId: 'f1', width: 0.5 } }]] } } } as Resource,
    ];
    const md = `See :ref{id=t2}.\n\n${para}`;
    const { pub, files, all } = await render([layOut(md, baseConfig, withCell(true))]);
    expectSound(pub, files);
    // The box at the picture's share of the cell (a bitmap is never set
    // past its print size), as tall as the crop: 0.9 of its width.
    const box = /<td[^>]*><span class="pt-crop" style="[^"]*width:([\d.]+)%;height:0;padding-top:([\d.]+)%"><img [^>]*f1\.png[^>]*style="[^"]*width:200%;left:-50%/.exec(all);
    expect(box).not.toBeNull();
    expect(Number(box![1])).toBeLessThanOrEqual(50);
    expect(Number(box![2]) / Number(box![1])).toBeCloseTo(0.9, 3);
    const plain = (await render([layOut(md, baseConfig, withCell(false))])).all;
    expect(plain).toMatch(/<td[^>]*><img [^>]*f1\.png[^>]*\/>/);
    expect(plain).not.toContain('pt-crop');
  });
});

describe('chips and clamped heading levels in reflowable EPUB (#2083)', () => {
  it('keeps chip colour on bold/italic chips and preserves visual level on clamped headings', async () => {
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, color: { hex: '#1d211c', model: 'hex' }, boldColor: { hex: '#2f6b3a', model: 'hex' } },
      chipStyles: [{ id: 'tag', background: { hex: '#c43f2a', model: 'hex' }, color: { hex: '#fbfaf5', model: 'hex' }, bold: true }],
      headings: {
        levels: [
          { level: 1, fontSize: { value: 24, unit: 'pt' } },
          { level: 2, fontSize: { value: 18, unit: 'pt' } },
          { level: 3, fontSize: { value: 11, unit: 'pt' }, fontWeight: 700, color: { hex: '#1d211c', model: 'hex' } },
          { level: 4, fontSize: { value: 8.5, unit: 'pt' }, fontWeight: 700, textTransform: 'uppercase', color: { hex: '#c43f2a', model: 'hex' } },
        ],
      },
      headingStyles: [{ id: 'kicker', color: { hex: '#2f6b3a', model: 'hex' } }],
    };
    const md = '# Issue\n\n:chip[NEWS]{style="tag"}\n\n## Notices\n\n#### Rents\n\nDue in April.\n\n#### Gate bed {style="kicker"}\n\nPlanted in March.';
    const { pub, files } = await render([layOut(md, cfg, [])]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toContain('.pt-chip strong, .pt-chip b, .pt-chip em, .pt-chip i {\n  color: inherit;\n}');
    expect(css).toMatch(/\.pt-hl-4 \{[^}]*color: #c43f2a;[^}]*text-transform: uppercase;/);
    expect(css.indexOf('.pt-hl-4 {')).toBeLessThan(css.indexOf('.hs-kicker {'));
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toMatch(/<h3 id="h-\d+" class="pt-hl-4">Rents<\/h3>/);
    expect(ch1).toMatch(/<h4 id="h-\d+" class="hs-kicker">Gate bed<\/h4>/);
  });

  it('colours .pt-code-title from label/codeStyle and keeps chip colour inside callouts (#2089)', async () => {
    const cfg: typeof baseConfig = {
      ...baseConfig,
      codeStyle: {
        background: { hex: '#0e1116', model: 'hex' },
        color: { hex: '#d3d9df', model: 'hex' },
        label: { color: { hex: '#3ddc84', model: 'hex' }, background: { hex: '#0e1116', model: 'hex' } },
      },
      chipStyles: [{ id: 'key', background: { hex: '#d3d9df', model: 'hex' }, color: { hex: '#1b1f24', model: 'hex' }, bold: true }],
      calloutStyles: [{
        id: 'sheet',
        background: { hex: '#0e1116', model: 'hex' },
        body: { color: { hex: '#d3d9df', model: 'hex' }, boldColor: { hex: '#f2b134', model: 'hex' } },
      }],
    };
    const md = '# Keys\n\n```bash backup.sh\necho ok\n```\n\n:::callout{type="sheet"}\n**Line**\n\n:chip[Ctrl]{style="key"} stop\n:::';
    const { pub, files } = await render([layOut(md, cfg, [])]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/\.pt-code-title \{[^}]*color: #3ddc84;/);
    expect(css).toContain('aside.pt-callout .pt-chip strong, aside.pt-callout .pt-chip b, aside.pt-callout .pt-chip em, aside.pt-callout .pt-chip i {\n  color: inherit;\n}');
  });

  it('styles inline code chips (.pt-chip-__postext-code) and honours codeStyle.titleStyle weight and size (#2194)', async () => {
    const cfg: typeof baseConfig = {
      ...baseConfig,
      codeStyle: {
        fontFamily: 'BIZ UDGothic',
        fontSize: { value: 8, unit: 'pt' },
        titleStyle: { fontFamily: 'BIZ UDGothic', fontSize: { value: 7, unit: 'pt' }, fontWeight: 400, color: { hex: '#0e5a6e', model: 'hex' } },
        inline: { fontSize: { value: 8.5, unit: 'pt' }, color: { hex: '#0e5a6e', model: 'hex' } },
      },
    };
    const md = '# Normalization\n\nCall `normalize()` to normalize.\n\n```python demo.py\nprint(1)\n```';
    const { pub, files } = await render([layOut(md, cfg, [])]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/\.pt-chip-__postext-code \{[^}]*font-family: "BIZ UDGothic"[^}]*color: #0e5a6e;[^}]*\}/);
    expect(css).toMatch(/\.pt-chip-__postext-code \{[^}]*padding: 0\.1em 0em;/);
    expect(css).toMatch(/\.pt-code-title \{[^}]*font-size: 0\.875em;[^}]*font-weight: 400;/);
  });

  it('resets horizontal table borders, sizes colgroup tables, keeps chips nowrap, and hangs tabbed list labels (#2090)', async () => {
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, tabStops: [{ position: 'end', align: 'end' }] },
      chipStyles: [{ id: 'marks', background: { hex: '#f3cdd4', model: 'hex' }, color: { hex: '#9b1c31', model: 'hex' }, bold: true }],
      tableStyles: [{ id: 'lines', rules: 'horizontal', borderColor: { hex: '#b9aeb0', model: 'hex' }, borderWidth: { value: 0.5, unit: 'pt' } }],
    };
    const res: Resource[] = [{
      id: 'ans', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
      placement: { position: 'here' },
      table: { styleId: 'lines', model: { columnWidths: [1, 5], rows: [[{ content: '**1 a)**' }, { content: '' }]] } },
    }];
    const md = '# Exam\n\n1. Explain your answer. :tab :chip[4 marks]{style="marks"}\n\n::resource{id="ans"}';
    const { pub, files } = await render([layOut(md, cfg, res)]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/\.pt-chip \{[^}]*white-space: nowrap;/);
    expect(css).toMatch(/\.pt-tab-fill \+ \.pt-tab-part \{[^}]*flex-shrink: 0;/);
    expect(css).toMatch(/li\.pt-li-tab > \.pt-lbl:first-child \{[^}]*position: absolute;/);
    expect(css).toMatch(/table\.pt-table-cols \{[^}]*width: 100%;/);
    expect(css).toMatch(/table\.pt-table-lines th, table\.pt-table-lines td \{[^}]*border: none;[^}]*border-block:/);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<li class="pt-li-tab"><span class="pt-lbl">1.</span> <span class="pt-tab-row">');
    expect(ch1).toContain('<table id="res-ans" class="pt-table-lines pt-table-cols">');
  });

  it('gives empty inline chips box height so blanks and checkboxes do not collapse (#2249)', async () => {
    const cfg: typeof baseConfig = {
      ...baseConfig,
      chipStyles: [
        { id: 'box', background: { hex: '#ffffff', model: 'hex' }, borderColor: { hex: '#1d659c', model: 'hex' }, borderWidth: { value: 0.9, unit: 'pt' }, paddingX: { value: 0.55, unit: 'em' }, paddingY: { value: 0.05, unit: 'em' } },
      ],
    };
    const md = '# Sheet\n\n- :chip[ ]{style="box"} Check me.\n- :chip[OK]{style="box"} Filled.';
    const { pub, files } = await render([layOut(md, cfg)]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/\.pt-chip-empty \{[^}]*height: 1\.2em;[^}]*vertical-align: -0\.25em;/);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<span class="pt-chip pt-chip-box pt-chip-empty"></span> Check me.');
    expect(ch1).toContain('<span class="pt-chip pt-chip-box">OK</span> Filled.');
  });

  it('honours chipStyles minWidth and asymmetric vertical padding in reflowable CSS (#2261)', async () => {
    const cfg: typeof baseConfig = {
      ...baseConfig,
      exerciseStyles: [{ id: 'ex', number: { shape: 'disc' }, options: { marker: 'circle' }, trueFalse: { look: 'boxes' } }],
    };
    const md = '# Sheet\n\n:::exercise{type="truefalse" style="ex"}\nMark T or F.\n\n- [x] Water is wet.\n:::\n';
    const { pub, files } = await render([layOut(md, cfg)]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/\.pt-chip-__postext-ex-ex-tick \{[^}]*min-width: 1\.05em;[^}]*box-sizing: border-box;[^}]*text-align: center;/);
    expect(css).toMatch(/\.pt-chip-__postext-ex-ex-number \{[^}]*padding: 0\.16em 0\.3em 0\.08em;[^}]*min-width: 1\.25em;/);
    // #2262: a statement before a fill tab keeps natural width (not pt-tab-rest) and first-line alignment.
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<span class="pt-tab-row pt-tab-cols"><span class="pt-tab-part" style="min-width:1.3em">1.</span><span class="pt-tab-gap" aria-hidden="true"></span><span class="pt-tab-part">Water is wet.</span><span class="pt-tab-fill" aria-hidden="true"></span>');
  });

  it('mirrors drawn exercise SVGs on RTL pages and isolates LTR SVG coordinates (#2262)', async () => {
    const cfg: typeof baseConfig = {
      ...baseConfig,
      locale: 'ar',
      direction: 'rtl',
      exerciseStyles: [{ id: 'ex', arithmetic: { division: 'bracket' } }],
    };
    const md = '# ورقة\n\n:::exercise{style="ex"}\nصِل.\n\n- التبخّر -> بخار\n- التكاثف -> قطرات\n:::\n\n:::exercise{type="arithmetic" style="ex"}\nاقسم.\n\n- ٨٦٤ ÷ ٤\n:::\n';
    const { pub, files } = await render([layOut(md, cfg)]);
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('class="pt-ex-drawing" direction="ltr"');
    expect(ch1).toContain('<g transform="translate(');
    expect(ch1).toContain('direction="rtl" unicode-bidi="isolate"');
    // In arithmetic 864 ÷ 4, digit ٨ must stand to the left of ٦ and ٤ in SVG x coordinates.
    const xOf = (ch: string) => {
      const m = new RegExp(`<text x="([\\d.]+)"[^>]*>${ch}</text>`).exec(ch1);
      return m ? Number(m[1]) : NaN;
    };
    expect(xOf('٨')).toBeLessThan(xOf('٦'));
  });

  it('honors narrower placement.width and align on tables with columnWidths (#2118)', async () => {
    const res: Resource[] = [
      {
        id: 'grid', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
        placement: { position: 'here', width: 0.48, align: 'center' },
        table: { model: { columnWidths: [1, 1, 1], rows: [[{ content: 'A' }, { content: 'B' }, { content: 'C' }]] } },
      },
      {
        id: 'left', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
        placement: { position: 'here', width: 0.5, align: 'left' },
        table: { model: { columnWidths: [1, 2], rows: [[{ content: 'X' }, { content: 'Y' }]] } },
      },
      {
        id: 'auto', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
        placement: { position: 'here', width: 0.6, align: 'center' },
        table: { model: { rows: [[{ content: 'A' }, { content: 'B' }]] } },
      },
    ];
    const md = '# Puzzles\n\n::resource{id="grid"}\n\n::resource{id="left"}\n\n::resource{id="auto"}';
    const { pub, files } = await render([layOut(md, baseConfig, res)]);
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<table id="res-grid" class="pt-table-cols" style="width:48%">');
    expect(ch1).toContain('<table id="res-left" class="pt-table-cols" style="width:50%;margin-inline:0 auto">');
    expect(ch1).toContain('<table id="res-auto">');
  });

  it('skips body hyphenation on ragged alignment and applies paragraphStyle spaceBetween to consecutive paragraphs (#2093)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, fontSize: pt(10), lineHeight: pt(14), textAlign: 'center' },
      paragraphStyles: [
        { id: 'dish', textAlign: 'left', marginTop: pt(14), spaceBetween: pt(7) },
        { id: 'notes', fontSize: pt(9), marginTop: pt(14) },
      ],
    };
    const md = '# Menu\n\n:::paragraphs{style="dish"}\nFirst dish\n\nSecond dish\n:::\n\n:::paragraphs{style="notes"}\nLine one\n\nLine two\n:::';
    const { pub, files } = await render([layOut(md, cfg, [])]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).not.toMatch(/body \{[^}]*hyphens: auto;/);
    expect(css).toContain('p.ps-dish + p.ps-dish {\n  margin-block-start: 0.7em;\n}');
    expect(css).toContain('p.ps-notes + p.ps-notes {\n  margin-block-start: 0em;\n}');
  });

  it('preserves table cell paragraph breaks as <br/> and keeps spaces after raw swatches across soft wraps (#2094)', async () => {
    const cfg: typeof baseConfig = {
      ...baseConfig,
      colorPalette: [{ id: 'amber', name: 'amber', value: { hex: '#f4b43a', model: 'hex' } }],
      chipStyles: [{ id: 'blanc', backgroundEnabled: false, borderWidth: { value: 0, unit: 'pt' }, color: { hex: '#ffffff', model: 'hex' } }],
    };
    const res: Resource[] = [{
      id: 'sched', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
      placement: { position: 'here' },
      table: {
        model: {
          headerRowCount: 1,
          rows: [
            [{ content: 'ROOM', isHeader: true }],
            [{ content: ':chip[**Opening**]{style="blanc"}\n:chip[Speaker Name]{style="blanc"}' }],
            [{ content: '**Talk title**\nSecond line' }],
          ],
        },
      },
    }];
    const md = '# Programme\n\n::resource{id="sched"}';
    const { pub, files } = await render([layOut(md, cfg, res)]);
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<span class="pt-chip pt-chip-blanc"><strong>Opening</strong></span><br/><span class="pt-chip pt-chip-blanc">Speaker Name</span>');
    expect(ch1).toContain('<strong>Talk title</strong><br/>Second line');

    // Soft wrap right after a raw swatch still separates the swatch from the next line's first word.
    const sink: TextSink = { inl: [] };
    const swLine = line([seg('Color '), { kind: 'swatch', text: '', width: 8, swatch: { color: '#f4b43a' } }]);
    const wordLine = line([seg('Amber')]);
    appendLine(sink, swLine, ctx('en'));
    appendLine(sink, wordLine, ctx('en'));
    expect(sink.inl.map((i) => (i.t === 'text' ? i.text : i.t === 'raw' ? '[raw]' : ''))).toEqual(['Color ', '[raw]', ' ', 'Amber']);
  });

  it('restores default heading margins when print advancedDesign zeroes both margins (#2098)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      headings: {
        levels: [
          {
            level: 1,
            marginTop: pt(0),
            marginBottom: pt(0),
            advancedDesign: { enabled: true, minHeight: pt(96), slot: { elements: [] } },
          },
          { level: 2, marginTop: pt(0), marginBottom: pt(0) },
        ],
      },
    };
    const md = '# Chapter One\n\n## Subhead\n\nOpening paragraph.';
    const { pub, files } = await render([layOut(md, cfg, [])]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/h1 \{[^}]*margin: 1\.5em 0 0\.5em;/);
    expect(css).toMatch(/h2 \{[^}]*margin: 0em 0 0em;/);
  });

  it('preserves advancedDesign heading {attr.*} metadata, callout paragraphSpacing: false, and unorderedLists margins (#2099)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const mm = (value: number) => ({ value, unit: 'mm' as const });
    const at = (to: 'container' | `#${string}`, edge: 'top-left' | 'top-right' | 'below') => ({ anchor: { to, edge } });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, paragraphSpacing: true },
      unorderedLists: { marginTop: pt(0), marginBottom: pt(0), itemSpacing: pt(0) },
      calloutStyles: [
        { id: 'sidebar', padding: { top: mm(4), right: mm(4), bottom: pt(0), left: mm(4) }, body: { paragraphSpacing: false } },
      ],
      headings: {
        levels: [
          {
            level: 1,
            breakBefore: { enabled: false },
            advancedDesign: {
              enabled: true,
              slot: {
                elements: [
                  { kind: 'text', id: 'name', content: '{titleText}', fontSize: pt(24), placement: at('container', 'top-left') },
                  { kind: 'text', id: 'role', content: '{attr.role}', fontSize: pt(9), placement: at('#name', 'below') },
                ],
              },
            },
          },
          {
            level: 3,
            advancedDesign: {
              enabled: true,
              slot: {
                elements: [
                  { kind: 'text', id: 'title', content: '{titleText}', fontSize: pt(10), placement: at('container', 'top-left') },
                  { kind: 'text', id: 'dates', content: '{attr.dates}', fontSize: pt(10), placement: at('container', 'top-right') },
                  { kind: 'text', id: 'org', content: '{attr.org}', fontSize: pt(10), italic: true, placement: at('#title', 'below') },
                ],
              },
            },
          },
        ],
      },
    };
    const md = [
      ':::callout{type="sidebar"}',
      'Madrid',
      '',
      'irene@example.com',
      ':::',
      '',
      '# Irene Salcedo {role="Book designer"}',
      '',
      '### Art director {org="Casa Albero" dates="2021 – present"}',
      '',
      '- Designed interiors and covers.',
    ].join('\n');
    const { pub, files } = await render([layOut(md, cfg, [])]);
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<h1 id="h-1">Irene Salcedo</h1>');
    expect(ch1).toContain('<p class="pt-heading-meta">Book designer</p>');
    expect(ch1).toContain('<h2 id="h-2" class="pt-hl-3">Art director</h2>');
    expect(ch1).toContain('<p class="pt-heading-meta">2021 – present · <em>Casa Albero</em></p>');
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/aside\.pt-callout-sidebar p \{[^}]*margin-block-end: 0;/);
    expect(css).toMatch(/ul \{[^}]*margin: 0em 0 0em;/);
    expect(css).toContain('aside.pt-callout > aside.pt-callout:first-child');
  });

  it('normalizes heading attr newlines, sizes narrowed figures, and scopes paragraphStyle marginBottom to group tails (#2100)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const at = (to: 'container' | `#${string}`, edge: 'top-left' | 'below') => ({ anchor: { to, edge } });
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="80" viewBox="0 0 200 80"><path d="M0 40H200" stroke="#000"/></svg>';
    const resources: Resource[] = [{
      id: 'sig', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0,
      svg: { fileId: 'sig.svg', width: 200, height: 80 }, altText: 'Signature',
      placement: { position: 'here', width: 0.3 },
    }];
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, fontSize: pt(10), lineHeight: pt(15), paragraphSpacing: true },
      paragraphStyles: [
        { id: 'stack', marginBottom: pt(15) },
        { id: 'colophon', fontSize: pt(7) },
      ],
      headings: {
        levels: [{
          level: 1,
          advancedDesign: {
            enabled: true,
            slot: {
              elements: [
                { kind: 'text', id: 'to', content: '{attr.to}', fontSize: pt(10), placement: at('container', 'top-left') },
                { kind: 'text', id: 'sub', content: '{titleText}', fontSize: pt(12), placement: at('#to', 'below') },
              ],
            },
          },
        }],
      },
    };
    const md = [
      '# Quotation {to="Acme GmbH\\nBerlin"}',
      '',
      'Sincerely,',
      '',
      '::resource{id="sig"}',
      '',
      ':::paragraphs{style="stack"}',
      'Martin Tessin',
      '',
      'Director',
      ':::',
      '',
      ':::paragraphs{style="stack"}',
      '**Enclosures**',
      '',
      'Schedule',
      ':::',
      '',
      ':::paragraphs{style="colophon"}',
      'Typeset in Postext.',
      ':::',
    ].join('\n');
    const { pub, files } = await render([layOut(md, cfg, resources)], {
      resourceBytes: (fileId) => (fileId === 'sig.svg' ? { bytes: new TextEncoder().encode(svg), mediaType: 'image/svg+xml' } : undefined),
    });
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<p class="pt-heading-meta">Acme GmbH, Berlin</p>');
    expect(ch1).not.toContain('\\n');
    expect(ch1).toContain('<figure id="res-sig" style="text-align:start"><img src="../images/sig.svg" alt="Signature" style="width:30%"/>');
    expect(ch1).toContain('<p class="ps-stack pt-ps-mid">Martin Tessin</p>');
    expect(ch1).toContain('<p class="ps-stack">Director</p>');
    expect(ch1).toContain('<p class="ps-stack pt-ps-mid"><strong>Enclosures</strong></p>');
    expect(ch1).toContain('<p class="ps-stack">Schedule</p>');
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toContain('p.ps-stack.pt-ps-mid {\n  margin-block-end: 0em;\n}');
    expect(css).toMatch(/p\.ps-colophon[^{]*\{[^}]*margin-block-end: 0;/);
  });

  it('emits openerBand heading attrs and callout-scoped paragraph-style rules with boldColor (#2101)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const hex = (v: string) => ({ hex: v, model: 'hex' as const });
    const at = (to: 'page' | `#${string}`, edge: 'top-left' | 'below') => ({ anchor: { to, edge } });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, fontSize: pt(28), lineHeight: pt(38), firstLineIndent: pt(0), paragraphSpacing: true, color: hex('#102a2c'), boldColor: hex('#102a2c') },
      headings: {
        levels: [{
          level: 1,
          span: 'page',
          fontSize: pt(56),
          lineHeight: pt(62),
          fontWeight: 800,
          color: hex('#2e7d4f'),
          breakBefore: { enabled: true, parity: 'any' },
          marginBottom: pt(0),
          advancedDesign: {
            enabled: true,
            minHeight: pt(200),
            slot: {
              elements: [
                { kind: 'text', id: 'meeting', content: '{attr.meeting}', fontSize: pt(20), placement: at('page', 'top-left') },
                { kind: 'text', id: 'title', content: '{titleText}', fontSize: pt(60), placement: at('#meeting', 'below') },
                { kind: 'text', id: 'authors', content: '{attr.authors}', fontSize: pt(24), placement: at('#title', 'below') },
              ],
            },
          },
        }],
      },
      calloutStyles: [
        { id: 'results', body: { fontSize: pt(22), lineHeight: pt(30) } },
        { id: 'panel', body: { fontSize: pt(22), lineHeight: pt(30) } },
      ],
      paragraphStyles: [
        { id: 'stat', fontSize: pt(150), lineHeight: pt(130), boldColor: hex('#d9572b'), containerSpacing: 'add' },
        { id: 'refs', fontSize: pt(19), lineHeight: pt(26), hangingIndent: pt(25), spaceBetween: pt(8), containerSpacing: 'add' },
      ],
    };
    const md = [
      '# Street trees {meeting="Climate 2026" authors="Amara Osei"}',
      '',
      'Summary paragraph.',
      '',
      ':::callout{type="results" title="Results"}',
      ':::paragraphs{style="stat"}',
      '**−4.2 °C**',
      ':::',
      '',
      'Air at head height.',
      ':::',
      '',
      ':::callout{type="panel" title="References"}',
      ':::paragraphs{style="refs"}',
      '[1] First paper.',
      '',
      '[2] Second paper.',
      ':::',
      ':::',
    ].join('\n');
    const { pub, files } = await render([layOut(md, cfg, [])]);
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<p class="pt-heading-meta">Climate 2026 · Amara Osei</p>');
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toContain('p.ps-stat strong, p.ps-stat b, aside.pt-callout p.ps-stat strong, aside.pt-callout p.ps-stat b {\n  color: #d9572b;\n}');
    expect(css).toMatch(/aside\.pt-callout-results p\.ps-stat \{\n {2}font-size: 6\.818em;\n {2}line-height: 0\.867;\n {2}text-indent: 0em;\n {2}margin-block-end: 0;\n\}/);
    expect(css).toMatch(/aside\.pt-callout-panel p\.ps-refs \{\n {2}font-size: 0\.864em;\n {2}line-height: 1\.368;\n {2}padding-inline-start: 1\.316em;\n {2}text-indent: -1\.316em;\n {2}margin-block-end: 0;\n\}/);
    expect(css).toContain('aside.pt-callout-panel p.ps-refs.pt-ps-mid {\n  margin-block-end: 0.421em;\n}');
  });
});

describe('callout titleStyle indent and lineHeight in reflowable EPUB (#2107)', () => {
  it('emits padding-inline-start and line-height for indented callout titles', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, fontSize: pt(12), lineHeight: pt(12) },
      calloutStyles: [{
        id: 'dialogue',
        backgroundEnabled: false,
        titleStyle: { fontWeight: 400, textTransform: 'uppercase', lineHeight: pt(12), indent: pt(86.4), gap: pt(0) },
      }],
    };
    const md = [':::callout{type="dialogue" title="Dora"}', 'Which car?', ':::'].join('\n');
    const { pub, files } = await render([layOut(md, cfg, [])]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/aside\.pt-callout-dialogue > \.pt-callout-title \{[^}]*line-height: 1;[^}]*padding-inline-start: 7\.2em;/);
  });
});

describe(':::space and :::pagebreak in reflowable EPUB (#2109)', () => {
  it('preserves explicit vertical space tiers and page breaks on headings and paragraphs', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, fontSize: pt(12), lineHeight: pt(18), textAlign: 'center', firstLineIndent: pt(0) },
      headings: {
        levels: [
          { level: 1, fontSize: pt(24), lineHeight: pt(36) },
          { level: 2, fontSize: pt(18), lineHeight: pt(27) },
          { level: 3, fontSize: pt(12), lineHeight: pt(18), marginTop: pt(0), marginBottom: pt(0) },
        ],
      },
    };
    const md = [
      '# The Temple',
      '',
      'First stanza.',
      '',
      ':::space',
      '',
      'Second stanza.',
      '',
      ':::space{lines=6}',
      '',
      '### Note',
      '',
      ':::pagebreak',
      '',
      '### Colophon',
      '',
      'Cambridge, 1633.',
    ].join('\n');
    const { pub, files } = await render([layOut(md, cfg, [])]);
    expectSound(pub, files);
    const body = files.get('text/chapter-001.xhtml')!;
    expect(body).toContain('<p class="pt-space-1">Second stanza.</p>');
    expect(body).toMatch(/<h2[^>]*class="[^"]*pt-space-3"[^>]*>Note<\/h2>/);
    expect(body).toMatch(/<h3[^>]*class="[^"]*pt-break-before"[^>]*>(?:<span epub:type="pagebreak"[^>]*><\/span>)?Colophon<\/h3>/);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toContain('.pt-chapter .pt-space-1 {\n  margin-block-start: 1.5rem;\n}');
    expect(css).toContain('.pt-chapter .pt-space-3 {\n  margin-block-start: 4.5rem;\n}');
    expect(css).toContain('.pt-chapter .pt-break-before {\n  page-break-before: always;\n  break-before: page;\n  margin-block-start: 3rem;\n}');
  });
});

describe('composite {attr.*} heading metadata in reflowable EPUB (#2112)', () => {
  it('emits composite attr templates and preserves superscript inline marks', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const at = (to: 'container' | `#${string}`, edge: 'top-left' | 'below') => ({ anchor: { to, edge } });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, fontSize: pt(10), lineHeight: pt(14) },
      headings: {
        levels: [{
          level: 1,
          numberingTemplate: '{1:I}',
          breakBefore: { enabled: false },
          advancedDesign: {
            enabled: true,
            slot: {
              elements: [
                { kind: 'text', id: 'number', content: 'Lettre {number}', fontSize: pt(9), placement: at('container', 'top-left') },
                { kind: 'text', id: 'title', content: '{titleText}', fontSize: pt(15), italic: true, placement: at('#number', 'below') },
                { kind: 'text', id: 'dateline', content: '{attr.place}, le {attr.date}.', fontSize: pt(10), italic: true, inlineMarks: true, placement: at('#title', 'below') },
              ],
            },
          },
        }],
      },
    };
    const md = [
      '# Frédéric à Voltaire {place="À Charlottembourg" date="6 juin 1740"}',
      '',
      'Mon cher ami,',
      '',
      '# Voltaire à Frédéric {place="À Paris" date="1^er^ avril 1778"}',
      '',
      'Sire,',
    ].join('\n');
    const { pub, files } = await render([layOut(md, cfg, [])]);
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<p class="pt-heading-meta"><em>À Charlottembourg, le 6 juin 1740.</em></p>');
    expect(ch1).toContain('<p class="pt-heading-meta"><em>À Paris, le 1</em><em><sup>er</sup></em><em> avril 1778.</em></p>');
  });

  it('inherits resourceTypes[].defaultPlacement width and align for non-wrapped figures (#2114)', async () => {
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="0 0 120 120"><circle cx="60" cy="60" r="50" fill="#a00"/></svg>';
    const resources: Resource[] = [
      {
        id: 'cherries', typeId: 'fregio', kind: 'svg', createdAt: 0, updatedAt: 0,
        svg: { fileId: 'cherries.svg', width: 120, height: 120 }, altText: 'Two cherries',
      },
      {
        id: 'wide', typeId: 'fregio', kind: 'svg', createdAt: 0, updatedAt: 0,
        svg: { fileId: 'wide.svg', width: 120, height: 120 }, altText: 'Full-width ornament',
        placement: { position: 'here', width: 1 },
      },
    ];
    const cfg: typeof baseConfig = {
      ...baseConfig,
      resourceTypes: [{
        id: 'fregio', name: 'Fregio', namePlural: 'Fregi', shortLabel: 'Fregio',
        captionPrefix: '', numberingTemplate: '{n}', resetOn: 'never', counterFormat: 'decimal',
        defaultPlacement: { position: 'here', width: 0.16, align: 'center' },
      }],
    };
    const md = '# Chapter I\n\nBody text.\n\n::resource{id="cherries"}\n\n::resource{id="wide"}';
    const { pub, files } = await render([layOut(md, cfg, resources)], {
      resourceBytes: (fileId) => (fileId === 'cherries.svg' || fileId === 'wide.svg'
        ? { bytes: new TextEncoder().encode(svg), mediaType: 'image/svg+xml' }
        : undefined),
    });
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toMatch(/<figure id="res-cherries"><img src="\.\.\/images\/[^"]+" alt="Two cherries" style="width:16%"\/><\/figure>/);
    expect(ch1).toMatch(/<figure id="res-wide"><img src="\.\.\/images\/[^"]+" alt="Full-width ornament"\/><\/figure>/);
  });

  it('emits non-decorative heading design images once and avoids doubling leading separators (#2117)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const mm = (value: number) => ({ value, unit: 'mm' as const });
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300" viewBox="0 0 400 300"><rect width="400" height="300" fill="#234"/></svg>';
    const resources: Resource[] = [
      { id: 'dawn', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0, svg: { fileId: 'dawn.svg', width: 400, height: 300 }, altText: 'Ridges at dawn' },
      { id: 'storm', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0, svg: { fileId: 'storm.svg', width: 800, height: 300 }, altText: 'Storm across the range' },
      { id: 'deco', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0, svg: { fileId: 'deco.svg', width: 40, height: 40 } },
    ];
    const plate = (id: string, resourceId: string, withCaption: boolean) => ({
      id,
      span: 'page' as const,
      advancedDesign: {
        enabled: true,
        slot: {
          elements: [
            { kind: 'image' as const, id: 'pic', resourceId, placement: { anchor: { to: 'page' as const, edge: 'top-left' as const }, size: { width: mm(200), height: mm(150) } } },
            { kind: 'image' as const, id: 'mark', resourceId: 'deco', decorative: true, placement: { anchor: { to: 'page' as const, edge: 'top-right' as const }, size: { width: mm(10), height: mm(10) } } },
            ...(withCaption
              ? [
                { kind: 'text' as const, id: 'num', content: '{attr.n}', fontSize: pt(13), placement: { anchor: { to: 'page' as const, edge: 'bottom-left' as const } } },
                { kind: 'text' as const, id: 'hour', content: '· {attr.hora}', fontSize: pt(8), placement: { anchor: { to: '#num' as const, edge: 'right-of' as const } } },
              ]
              : []),
          ],
        },
      },
    });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      headings: { levels: [{ level: 1, breakBefore: { enabled: false } }] },
      headingStyles: [
        plate('plate', '{attr.art}', true),
        plate('spread-right', '{attr.art}', false),
      ],
    };
    const md = [
      '# Dawn {style="plate" art="dawn" n="I" hora="08:12"}',
      '',
      '# Storm {style="plate" art="storm" n="III" hora="16:40"}',
      '',
      '# Storm {style="spread-right" art="storm"}',
    ].join('\n');
    const { pub, files } = await render([layOut(md, cfg, resources)], {
      resourceBytes: (fileId) => (['dawn.svg', 'storm.svg', 'deco.svg'].includes(fileId)
        ? { bytes: new TextEncoder().encode(svg), mediaType: 'image/svg+xml' }
        : undefined),
    });
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<p class="pt-heading-meta">I · 08:12</p>');
    expect(ch1).not.toContain('· ·');
    expect(ch1).toMatch(/<figure id="hd-[^"]+"><img src="\.\.\/images\/[^"]*dawn[^"]*" alt="Ridges at dawn"\/><\/figure>/);
    const stormMatches = ch1.match(/alt="Storm across the range"/g) ?? [];
    expect(stormMatches).toHaveLength(1);
    const stormHeadings = ch1.match(/>Storm<\/h1>/g) ?? [];
    expect(stormHeadings).toHaveLength(1);
    expect(ch1).not.toContain('deco');
  });

  it('hangs bodyText.hangingIndent, aligns non-final fixed end tab stops, and drops split-title heading meta (#2119)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const mm = (value: number) => ({ value, unit: 'mm' as const });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, firstLineIndent: mm(5), hangingIndent: true },
      headings: { textAlign: 'center', levels: [{ level: 1, breakBefore: { enabled: false } }] },
      headingStyles: [{
        id: 'playbill',
        span: 'page',
        advancedDesign: {
          enabled: true,
          slot: {
            elements: [
              { kind: 'text', id: 'a', content: '{attr.small}', fontSize: pt(14), italic: true, placement: { anchor: { to: 'page', edge: 'top' }, offset: { y: mm(20) } } },
              { kind: 'text', id: 'b', content: '{attr.big}', fontSize: pt(30), placement: { anchor: { to: 'page', edge: 'top' }, offset: { y: mm(30) } } },
              { kind: 'text', id: 't', content: '{attr.theatre}', fontSize: pt(9), placement: { anchor: { to: 'page', edge: 'top' }, offset: { y: mm(60) } } },
            ],
          },
        },
      }],
      paragraphStyles: [
        { id: 'dir', textAlign: 'center', firstLineIndent: pt(0) },
        { id: 'scene', textAlign: 'left', firstLineIndent: pt(0), tabStops: [{ position: mm(15), align: 'end' }, { position: mm(17) }] },
      ],
    };
    const md = [
      '# The Tempest {style="playbill" small="The" big="Tempest" theatre="Globe Theatre"}',
      '',
      ':::paragraphs{style="scene"}',
      ':tab Act I :tab A ship at sea.',
      ':::',
      '',
      ':::paragraphs{style="dir"}',
      '*[A tempestuous noise of thunder.]*',
      ':::',
      '',
      '**MASTER.** Boatswain!',
    ].join('\n');
    const { pub, files } = await render([layOut(md, cfg)]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/^p \{\n {2}margin: 0;\n {2}padding-inline-start: [\d.]+em;\n {2}text-indent: -[\d.]+em;\n\}/m);
    expect(css).toMatch(/p\.ps-dir \{\n {2}padding-inline-start: 0;\n\}/);
    expect(css).toMatch(/p\.pt-heading-meta \{[^}]*padding-inline-start: 0;[^}]*text-align: center;/);
    expect(css).toContain('.pt-tab-end {');
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<p class="pt-heading-meta">Globe Theatre</p>');
    expect(ch1).not.toContain('Tempest · Globe');
    expect(ch1).toMatch(/<span class="pt-tab-row pt-tab-cols"><span class="pt-tab-part pt-tab-end" style="min-width:[\d.]+em">Act I<\/span><span class="pt-tab-gap" aria-hidden="true"><\/span><span class="pt-tab-part pt-tab-rest">A ship at sea\.<\/span><\/span>/);
  });

  it('styles vertical-rl covers horizontally and uses block-axis margins and vertical figure bounds (#2124)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      locale: 'zh-Hant',
      layout: { writingMode: 'vertical-rl' },
      page: { ...baseConfig.page, binding: 'right' },
      headings: {
        levels: [{
          level: 1,
          marginBottom: pt(0),
          advancedDesign: { enabled: true, minHeight: pt(95), slot: { elements: [] } },
        }],
      },
    };
    const { pub, files } = await render(
      [layOut('# 第一回\n\n話說天下大勢，分久必合，合久必分。', cfg)],
      { metadata: { title: '三國演義', language: 'zh-Hant' }, cover: { bytes: PNG, mediaType: 'image/png', alt: '三國演義' } },
    );
    expectSound(pub, files);
    expect(files.get('text/cover.xhtml')).toContain('class="pt-cover"');
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/html\.pt-cover \{[^}]*writing-mode: horizontal-tb;/);
    expect(css).toMatch(/body\.pt-cover \{[^}]*margin: 0;[^}]*padding: 0;/);
    expect(css).toMatch(/body\.pt-cover img \{[^}]*max-width: 100%;[^}]*max-height: 100vh;/);
    expect(css).toMatch(/body \{[^}]*padding: 1em 0;/);
    expect(css).toMatch(/h1 \{[^}]*margin: 0 1\.5em 0 0\.5em;/);
    expect(css).toMatch(/figure \{[^}]*margin: 0 1em;/);
    expect(css).toMatch(/figure img \{[^}]*max-height: calc\(100vh - 2em\);/);
  });

  it('suppresses first-line indent after p.pt-heading-meta when indentAfterHeading is false (#2156)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, firstLineIndent: pt(14), indentAfterHeading: false },
      headings: {
        levels: [{
          level: 1,
          advancedDesign: {
            enabled: true,
            minHeight: pt(80),
            slot: {
              elements: [
                { kind: 'text', id: 'title', content: '{titleText}', fontSize: pt(20), placement: { anchor: { to: 'container', edge: 'top-left' } } },
                { kind: 'text', id: 'byline', content: '{attr.byline}', fontSize: pt(10), placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(28) } } },
              ],
            },
          },
        }],
      },
    };
    const { pub, files } = await render([layOut('# Acts and Omissions {byline="Harriet Okafor"}\n\nFirst paragraph.\n\nSecond paragraph.', cfg)]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/p\.pt-heading-meta \+ p[^{]*\{\n {2}text-indent: 0;\n\}/);
    expect(files.get('text/chapter-001.xhtml')).toContain('<p class="pt-heading-meta">Harriet Okafor</p>');
  });

  it('hoists :::pagebreak before a titled callout onto <aside> instead of splitting title from body (#2180)', async () => {
    const cfg: typeof baseConfig = {
      ...baseConfig,
      calloutStyles: [{ id: 'imprint', placement: 'bottom', backgroundEnabled: false }],
    };
    const md = '# Title\n\n:::pagebreak\n\n:::callout{type="imprint" title="Imprint"}\nFirst line.\n\nSecond line.\n:::';
    const { pub, files } = await render([layOut(md, cfg)]);
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('<aside class="pt-callout pt-callout-imprint pt-break-before">');
    expect(ch1).toContain('<p class="pt-callout-title">Imprint</p>\n<p>First line.</p>');
  });

  it('preserves drop-cap initials on justified and inline-marked {attr.*} heading design blocks (#2215)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      headings: {
        levels: [{
          level: 1,
          advancedDesign: {
            enabled: true,
            minHeight: pt(160),
            slot: {
              elements: [
                { kind: 'text', id: 'title', content: '{titleText}', fontSize: pt(20), placement: { anchor: { to: 'container', edge: 'top-left' } } },
                { kind: 'text', id: 'lead', content: '{attr.lead}', fontSize: pt(10), align: 'justify', dropCap: { lines: 3 }, placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(28) }, size: { width: pt(180) } } },
                { kind: 'text', id: 'note', content: '{attr.note}', fontSize: pt(10), inlineMarks: true, dropCap: { lines: 2 }, placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(96) }, size: { width: pt(180) } } },
              ],
            },
          },
        }],
      },
    };
    const md = '# Salt Rakers {lead="At five in the morning the brine in the pans has the colour of pewter and stays cool until sunrise." note="By *dawn* the salt rolls into a ridge along the eastern edge of the basin."}\n\nBody paragraph.';
    const { pub, files } = await render([layOut(md, cfg)]);
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    expect(ch1).toContain('At five in the morning the brine');
    expect(ch1).toContain('By <em>dawn</em> the salt rolls');
  });

  it('caps wide fill-in chips and lets multi-stop tab rows shrink without overflowing (#2278)', async () => {
    const mm = (value: number) => ({ value, unit: 'mm' as const });
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      layout: { layoutType: 'single' },
      page: { ...baseConfig.page, sizePreset: 'custom', width: mm(210), height: mm(270), margins: { top: mm(20), bottom: mm(20), left: mm(20), right: mm(20) } },
      chipStyles: [
        { id: 'line', backgroundEnabled: false, underline: 'solid', borderColor: { hex: '#6a6355', model: 'hex' }, borderWidth: pt(0.5), minWidth: mm(145) },
        { id: 'mid', backgroundEnabled: false, underline: 'solid', borderColor: { hex: '#6a6355', model: 'hex' }, borderWidth: pt(0.5), minWidth: mm(58) },
      ],
      paragraphStyles: [
        { id: 'field', tabStops: [24, 92, 110].map((v) => ({ position: mm(v) })) },
      ],
    };
    const md = [
      '# Details',
      '',
      ':::paragraphs{style="field"}',
      'Name :tab :chip[ ]{style="line"}',
      '',
      'Town :tab :chip[ ]{style="mid"} :tab State :tab :chip[ ]{style="mid"}',
      ':::',
    ].join('\n');
    const { pub, files } = await render([layOut(md, cfg)]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toMatch(/\.pt-chip \{[^}]*max-width: 100%;/);
    expect(css).toMatch(/\.pt-chip-line \{[^}]*min-width: min\([\d.]+em, 100%\);/);
    expect(css).toMatch(/\.pt-tab-rest \{[^}]*min-width: 0;/);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    // First column keeps its minimum width; intermediate tab-rest columns use max-width so narrow viewports shrink cleanly.
    expect(ch1).toMatch(/<span class="pt-tab-part" style="min-width:[\d.]+em">Town<\/span>/);
    expect(ch1).toMatch(/<span class="pt-tab-part pt-tab-rest" style="max-width:[\d.]+em">\s*<span class="pt-chip pt-chip-mid pt-chip-empty"><\/span>\s*<\/span>/);
    expect(ch1).toMatch(/<span class="pt-tab-part pt-tab-rest" style="max-width:[\d.]+em">\s*State\s*<\/span>/);
  });

  it('places a floated figure after p.pt-heading-meta instead of splitting heading from kicker (#2297)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      headings: {
        levels: [{
          level: 1,
          advancedDesign: {
            enabled: true,
            minHeight: pt(60),
            slot: {
              elements: [
                { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontSize: pt(9), placement: { anchor: { to: 'container', edge: 'top-left' } } },
                { kind: 'text', id: 'title', content: '{titleText}', fontSize: pt(20), placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(16) } } },
              ],
            },
          },
        }],
      },
    };
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80"><rect width="120" height="80" fill="#ff3ea5"/></svg>';
    const resources: Resource[] = [{
      id: 'wall',
      typeId: 'figure',
      kind: 'svg',
      createdAt: 0,
      updatedAt: 0,
      svg: { fileId: 'wall.svg', width: 120, height: 80 },
      placement: { position: 'top' },
      caption: 'The wall behind the venue.',
      altText: 'Posters on a brick wall.',
    }];
    const md = '# The wall {kicker="Scene"}\n\n::resource{id="wall"}\n\nBehind the venue there is an alley.';
    const { pub, files } = await render([layOut(md, cfg, resources)], {
      resourceBytes: (fileId) => (fileId === 'wall.svg' ? { bytes: new TextEncoder().encode(svg), mediaType: 'image/svg+xml' } : undefined),
    });
    expectSound(pub, files);
    const ch1 = files.get('text/chapter-001.xhtml')!;
    const h1Pos = ch1.indexOf('>The wall</h1>');
    const metaPos = ch1.indexOf('<p class="pt-heading-meta">Scene</p>');
    const figPos = ch1.indexOf('<figure id="res-wall"');
    expect(h1Pos).toBeGreaterThan(-1);
    expect(metaPos).toBeGreaterThan(h1Pos);
    expect(figPos).toBeGreaterThan(metaPos);
  });

  it('suppresses first-line indent on the opening paragraph inside callouts when indentAfterHeading is false (#2384)', async () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const cfg: typeof baseConfig = {
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, firstLineIndent: pt(14), indentAfterHeading: false },
      calloutStyles: [{ id: 'abstract', title: 'Abstract', body: { fontSize: pt(9), lineHeight: pt(13), textAlign: 'left' } }],
    };
    const md = '# Study\n\n:::callout{type="abstract"}\nOpening paragraph.\n\nSecond paragraph.\n:::';
    const { pub, files } = await render([layOut(md, cfg)]);
    expectSound(pub, files);
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(css).toContain('aside.pt-callout-abstract > .pt-callout-title + p');
    expect(css).toMatch(/aside\.pt-callout-abstract > p:first-child, aside\.pt-callout-abstract > \.pt-callout-title \+ p, aside\.pt-callout-abstract > \.pt-callout-icon \+ p \{\n {2}text-indent: 0;\n\}/);
    // When indentFirstInBox is explicitly true, the opening paragraph keeps its indent.
    const cfgKeep: typeof baseConfig = {
      ...cfg,
      bodyText: { ...cfg.bodyText, indentFirstInBox: true },
    };
    const { pub: pubKeep, files: filesKeep } = await render([layOut(md, cfgKeep)]);
    expectSound(pubKeep, filesKeep);
    const cssKeep = String(pubKeep.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(cssKeep).not.toContain('aside.pt-callout-abstract > .pt-callout-title + p');
  });
});
