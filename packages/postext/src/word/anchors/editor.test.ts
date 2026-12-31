// An application may use ids that are not valid project paths and supply
// the same text twice. No cross-chapter edit may be inferred from them.
// @ts-expect-error -- Node built-in, compiled without @types/node.
import { readFileSync } from 'node:fs';
import { planWordFonts } from '../fonts/index.js';
import { describe, expect, it } from 'vitest';
import { strFromU8, unzipSync } from '../../util/compress.js';
import { semanticDocx, semanticExportMap, SEMANTIC_ENGINE } from '../semantic/index.js';
import { readExportMap } from './exportMap.js';
import { readExportTrace } from './trace.js';

const chapters = [
  { id: 'editor://desk/../📘 B', title: '', markdown: '# One\n\nSame text.\n\nA note.[^n]\n\n[^n]: First note.\n' },
  { id: 'editor://desk/../📘 A', markdown: '# Two\n\nSame text.\n' },
];

describe.each(['plain', 'book'] as const)('editable %s document', design => {
  it('can reconstruct its own map, trace, body and notes with opaque review keys', async () => {
    const options = { chapters, config: {}, design, date: '2026-03-08T10:12:34.123Z' };
    const generated = await semanticExportMap(options);
    const files = unzipSync(await semanticDocx(options));
    const map = readExportMap(files)!;
    expect(map).toEqual(generated.map);
    const core = strFromU8(files['docProps/core.xml']!);
    expect(core).not.toMatch(/<dc:(?:creator|title|language)>/);
    expect(core).toContain('2026-03-08T10:12:34Z');
    expect(map.engine).toBe(SEMANTIC_ENGINE);
    expect(map.createdAt).toBe(options.date);
    expect(map.chapters[0]).toMatchObject({ title: '' });
    expect(map.chapters[1]).not.toHaveProperty('title');
    expect(map.snapshot?.chapters).toEqual(chapters.map(({ id, markdown }) => ({ id, markdown })));
    expect(readExportTrace(files)).toEqual(generated.trace);
    expect(strFromU8(files['word/document.xml']!)).toContain(generated.parts.body);
    expect(generated.parts.footnotes).toHaveLength(1);
    expect(strFromU8(files['word/footnotes.xml']!)).toContain(generated.parts.footnotes[0]);
    expect(strFromU8(files['word/styles.xml']!)).toContain(generated.parts.styles);
  });
});

it('embeds only prepared Word faces and preserves the application family', async () => {
  const face = readFileSync(new URL('../../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url));
  const fonts = await planWordFonts([{ family: 'Lora', weight: 400, style: 'normal', files: [new Uint8Array(face)] }],
    { familySuffix: ' Desk' });
  expect(fonts.warnings).toEqual([]);
  const options = { chapters, fonts, config: { bodyText: { fontFamily: 'Lora' } } };
  const book = unzipSync(await semanticDocx(options));
  expect(Object.keys(book).filter(name => name.endsWith('.odttf'))).toEqual(['word/fonts/font1.odttf']);
  expect(strFromU8(book['word/styles.xml']!)).toContain('w:ascii="Lora Desk"');
  expect(strFromU8(book['word/fontTable.xml']!)).toContain('w:name="Lora Desk"');
  expect(book['word/fonts/font1.odttf']!.byteLength).toBe(fonts.faces[0]!.bytes.byteLength);
  const review = unzipSync(await semanticDocx({ ...options, design: 'plain' }));
  expect(Object.keys(review).some(name => name.endsWith('.odttf'))).toBe(false);
  expect(strFromU8(review['word/styles.xml']!)).not.toContain('Lora Desk');
});

it.each(['artwork.svg', 'db://desk/../art.svg', 'preset.json'])('keeps the SVG and the host PNG for handle %s', async (fileId) => {
  const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="60" height="30"><rect width="60" height="30" fill="#227799"/></svg>';
  const bytes = new TextEncoder().encode(svg);
  const png = new Uint8Array(readFileSync(new URL('../../__tests__/raster/fixtures/src.png', import.meta.url)));
  const sizes: number[][] = [];
  const options = {
    chapters: [{ id: 'one', markdown: 'A plate.\n\n::resource{id="blue"}\n\nThe end.' }],
    config: {},
    resources: [{
      id: 'blue', kind: 'svg' as const, typeId: 'figure', createdAt: 0, updatedAt: 0,
      placement: { position: 'here' as const, align: 'left' as const },
      svg: { fileId, width: 60, height: 30 },
    }],
    resourceBytes: (id: string) => id === fileId ? bytes : undefined,
    rasterizeSvg: async (value: string, w: number, h: number) => {
      expect(value).toContain('<rect');
      sizes.push([w, h]);
      return png;
    },
  };
  const files = unzipSync(await semanticDocx(options));
  expect(sizes).toHaveLength(1);
  const [width, height] = sizes[0]!;
  expect(height).toBeGreaterThan(0);
  expect(Math.abs(width! - 2 * height!)).toBeLessThanOrEqual(1);
  const names = Object.keys(files);
  expect(names.filter(name => name.endsWith('.svg'))).toHaveLength(1);
  expect(files[names.find(name => name.endsWith('.png'))!]).toEqual(png);
});

it('keeps an empty draft free of synthetic titles or chapters', async () => {
  const options = { chapters: [], config: {}, date: '2026-03-08T10:12:34.123Z' };
  const expected = await semanticExportMap(options);
  const files = unzipSync(await semanticDocx(options));
  expect(expected.map.chapters).toEqual([]);
  expect(readExportMap(files)).toEqual(expected.map);
  expect(strFromU8(files['docProps/core.xml']!)).not.toContain('document');
});
