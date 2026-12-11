import { describe, it, expect } from 'vitest';
import { parseMarkdown } from '../../parse/index.js';
import { splitTableRow, delimiterRow, readPipeTable } from '../../parse/gfm/tables.js';
import { blockImageOf } from '../../parse/gfm/images.js';
import { collectLinkDefinitions, rewriteGfmLinks, scanGfmLinks } from '../../parse/gfm/links.js';
import { isThematicBreak } from '../../parse/gfm/breaks.js';
import { normalizeGfm } from '../../pipeline/resources/gfmNormalize.js';
import { collectContentWarnings } from '../../pipeline/contentWarnings.js';
import { migrateConfig, CONFIG_VERSION } from '../../bundle/configVersion.js';
import type { Resource } from '../../types.js';

const gfm = { gfm: true };

describe('pipe tables (#1950)', () => {
  it('splits rows at pipes, keeping escaped ones', () => {
    expect(splitTableRow('| a | b \\| c | `x` |')).toEqual(['a', 'b | c', '`x`']);
    expect(splitTableRow('a | b')).toEqual(['a', 'b']);
    expect(splitTableRow('no pipe')).toBeUndefined();
  });

  it('reads the alignment of each column', () => {
    expect(delimiterRow('|:--|:-:|--:|---|')).toEqual(['left', 'center', 'right', undefined]);
    expect(delimiterRow('---')).toBeUndefined();
    expect(delimiterRow('| a | b |')).toBeUndefined();
  });

  it('reads a table with ragged rows, <br> and a caption with an id', () => {
    const lines = ['| A | B |', '|---|---|', '| 1 | two<br>lines |', '| 3 |', '', 'Table: Results of the trial {#tbl:trial}'];
    const t = readPipeTable(lines, 0, new Map())!;
    expect(t.endLine).toBe(6);
    expect(t.resource.id).toBe('tbl:trial');
    expect(t.resource.typeId).toBe('table');
    expect(t.resource.caption).toBe('Results of the trial');
    expect(t.resource.table!.model.rows.map((r) => r.map((c) => c.content))).toEqual([['A', 'B'], ['1', 'two\nlines'], ['3', '']]);
  });

  it('weighs each column by its longest word and half its longest line', () => {
    const lines = ['| # | Quantity | Unit |', '|---|---|---|', '| 1 | Air temperature in the **screen** | °C |', '| 2 | A [link](https://example.com/a/very/long/address/that/is/not/printed) | x<br>much longer second line here |'];
    const t = readPipeTable(lines, 0, new Map())!;
    expect(t.resource.table!.model.columnWidths).toEqual([6, 25, 22]);
  });

  it('reads a caption above the table', () => {
    const lines = ['Table: Prices', '', 'a | b', '--|--', '1 | 2'];
    const t = readPipeTable(lines, 0, new Map())!;
    expect(t.resource.caption).toBe('Prices');
    expect(t.endLine).toBe(5);
  });

  it('becomes an unnumbered resource block where it stands, ending the paragraph above it', () => {
    const blocks = parseMarkdown('Text right above\n| a | b |\n|---|---|\n| 1 | 2 |\nText after.', gfm);
    expect(blocks.map((b) => b.type)).toEqual(['paragraph', 'resourceBlock', 'paragraph']);
    const g = blocks[1]!.gfm!;
    expect(g.construct).toBe('table');
    if (g.construct === 'table') {
      expect(g.resource.typeId).toBe('unnumbered');
      expect(g.resource.placement?.position).toBe('here');
    }
    expect(blocks[1]!.resourceId).toMatch(/^gfm-table-/);
  });

  it('is text without the option, and inside code fences', () => {
    expect(parseMarkdown('| a | b |\n|---|---|').map((b) => b.type)).toEqual(['paragraph']);
    expect(parseMarkdown('```\n| a | b |\n|---|---|\n```', gfm).map((b) => b.type)).toEqual(['code']);
  });
});

describe('images alone on their line (#1950)', () => {
  it('reads the alt text, address, title, link and id', () => {
    expect(blockImageOf('![A map](img/map.png "The town in 1850")', new Map())).toMatchObject({ alt: 'A map', src: 'img/map.png', title: 'The town in 1850' });
    expect(blockImageOf('[![Logo](logo.svg)](https://postext.dev)', new Map())).toMatchObject({ src: 'logo.svg', href: 'https://postext.dev' });
    expect(blockImageOf('![Plan](<my plan.png>){#fig:plan}', new Map())).toMatchObject({ id: 'fig:plan', src: 'my plan.png' });
    expect(blockImageOf('![Ref][logo]', new Map([['logo', { url: 'logo.png' }]]))).toMatchObject({ src: 'logo.png' });
    expect(blockImageOf('![a](x.png) and text', new Map())).toBeUndefined();
  });
});

describe('thematic breaks (#1950)', () => {
  it('reads ---, *** and ___ with spaces', () => {
    for (const l of ['---', '***', '___', '- - -', ' * * * ', '_____']) expect(isThematicBreak(l)).toBe(true);
    for (const l of ['--', '-- -x', '- item', '***bold***']) expect(isThematicBreak(l)).toBe(false);
  });

  it('is a space directive that ends a paragraph, before a list item', () => {
    const blocks = parseMarkdown('A paragraph\n---\n\n* * *\n\n- item', gfm);
    expect(blocks.map((b) => [b.type, b.gfm?.construct])).toEqual([['paragraph', undefined], ['directive', 'break'], ['directive', 'break'], ['listItem', undefined]]);
  });
});

describe('reference links and autolinks (#1950)', () => {
  const defs = collectLinkDefinitions('Text.\n\n[Guide]: https://postext.dev/docs "Docs"\n[^1]: a note\n```\n[x]: nope\n```').defs;

  it('collects definitions, not footnotes nor fenced lines', () => {
    expect([...defs.keys()]).toEqual(['guide']);
    expect(defs.get('guide')).toEqual({ url: 'https://postext.dev/docs', title: 'Docs' });
  });

  it('rewrites full, collapsed and shortcut references and autolinks', () => {
    expect(rewriteGfmLinks('See [the docs][guide], [Guide][] or [guide].', defs).text).toBe('See [the docs](<https://postext.dev/docs>), [Guide](<https://postext.dev/docs>) or [guide](<https://postext.dev/docs>).');
    expect(rewriteGfmLinks('Go to <https://a.org/x_y*z> or <me@b.org>.', defs).text).toBe('Go to [https://a.org/x\\_y\\*z](<https://a.org/x_y*z>) or [me@b.org](<mailto:me@b.org>).');
  });

  it('leaves footnotes, citations, directives, code and unknown labels alone', () => {
    expect(scanGfmLinks('[^1] [@key] :span[guide]{style=x} `[guide]` [unknown][nope] [x](y)', defs)).toEqual([]);
  });

  it('parses them as links with the [id] mapped to nothing', () => {
    const md = 'Read [the docs][guide]. See <https://example.org>.\n\n[guide]: https://postext.dev';
    const blocks = parseMarkdown(md, gfm);
    expect(blocks).toHaveLength(1);
    const b = blocks[0]!;
    expect(b.text).toBe('Read the docs. See https://example.org.');
    const links = b.spans.flatMap((s) => s.links ?? []);
    expect(links.map((l) => l.href)).toEqual(['https://postext.dev', 'https://example.org']);
    // The period after the reference maps to the source's, past `[guide]`.
    const dot = b.text.indexOf('.');
    expect(md[b.sourceMap[dot]!]).toBe('.');
    expect(b.sourceMap[dot]).toBe(md.indexOf('].') + 1);
  });
});

const map: Resource = {
  id: 'map', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0,
  bitmap: { fileId: 'resources/map.png', format: 'png', width: 400, height: 300 },
};

describe('Normalise to Postext (#1950)', () => {
  it('rewrites tables, images and links into Postext Markdown', () => {
    const md = '---\ntitle: T\n---\n# T\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n![Map](./map.png "Old town")\n\n![Gone](nope.png)\n\nSee [docs][d] and <https://x.org>.\n\n[d]: https://postext.dev\n';
    const n = normalizeGfm(md, [map]);
    expect(n.markdown).toBe('---\ntitle: T\n---\n# T\n\n::resource{id="table-1"}\n\n::resource{id="figure-1"}\n\n![Gone](nope.png)\n\nSee [docs](<https://postext.dev>) and [https://x.org](<https://x.org>).\n');
    expect(n.tables).toBe(1);
    expect(n.images).toBe(1);
    expect(n.links).toBe(2);
    expect(n.unresolved).toEqual(['nope.png']);
    const fig = n.resources.find((r) => r.id === 'figure-1')!;
    expect(fig).toMatchObject({ kind: 'bitmap', caption: 'Old town', altText: 'Map', typeId: 'figure' });
    expect(fig.bitmap!.fileId).toBe('resources/map.png');
    expect(n.resources.find((r) => r.id === 'table-1')!.typeId).toBe('unnumbered');
  });
});

describe('content warnings (#1950)', () => {
  it('lists each conversion and the images left out', () => {
    const md = '| a |\n|---|\n| 1 |\n\n---\n\n![x](missing.png)\n\nText ![y](inline.png) and <https://a.org>.';
    const res = [{ ...map }];
    const tables = parseMarkdown(md, gfm).flatMap((b) => (b.gfm?.construct === 'table' ? [b.gfm.resource] : []));
    const w = collectContentWarnings(md, undefined, [...res, ...tables]);
    const kinds = w.map((x) => (x.kind === 'gfmConverted' ? `${x.kind}:${x.construct}` : x.kind)).sort();
    expect(kinds).toEqual(['gfmConverted:autolink', 'gfmConverted:break', 'gfmConverted:table', 'gfmImageUnresolved', 'gfmInlineImage']);
    const lost = w.find((x) => x.kind === 'gfmImageUnresolved')!;
    expect(md.slice(lost.sourceStart, lost.sourceEnd)).toBe('![x](missing.png)');
  });
});

describe('migration (#1950)', () => {
  it('pins a book stored before 1.119 whose text holds GFM to compat none', () => {
    expect(CONFIG_VERSION).toBe(24);
    expect(migrateConfig({}, 22, { content: 'a\n\n---\n\nb' })).toEqual({ markdown: { compat: 'none' } });
    expect(migrateConfig({}, 22, { content: '| a |\n|---|' })).toEqual({ markdown: { compat: 'none' } });
    expect(migrateConfig({}, 22, { content: 'see <https://x.org>' })).toEqual({ markdown: { compat: 'none' } });
    const plain = {};
    expect(migrateConfig(plain, 22, { content: 'Just text, a - b, and a: b.' })).toBe(plain);
    // An image or a definition alone on its line pins; a footnote, front
    // matter and a long run of the same character do not, quickly.
    expect(migrateConfig({}, 22, { content: '![Map](map.png)' })).toEqual({ markdown: { compat: 'none' } });
    expect(migrateConfig({}, 22, { content: '[gh]: https://github.com' })).toEqual({ markdown: { compat: 'none' } });
    expect(migrateConfig(plain, 22, { content: '[^1]: A note.\n\nText.[^1]' })).toBe(plain);
    expect(migrateConfig(plain, 22, { content: '---\ntitle: T\n---\n\nText.' })).toBe(plain);
    const t0 = Date.now();
    for (const run of ['!'.repeat(50000), '['.repeat(50000), '#'.repeat(50000)]) expect(migrateConfig(plain, 22, { content: run })).toBe(plain);
    expect(Date.now() - t0).toBeLessThan(2000);
  });
});
