// The BITS writer (#2005) on the fixture book: the golden file, the book's
// metadata, its parts and chapters, the lists it prints and the checks.

import { describe, expect, it } from 'vitest';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import * as fs from 'node:fs';
import { bitsChecks, bitsDoctype, jatsPackage } from '../index.js';
import { all, child, parseXml, text, type XmlElement } from '../checks/dom.js';
import { unzipSync } from '../../util/compress.js';
import { BOOK_CONFIG } from '../__fixtures__/book.js';
import { writeBook } from './writeBook.js';

const { existsSync, readFileSync, writeFileSync } = fs as {
  existsSync: (p: URL) => boolean;
  readFileSync: (p: URL, e: 'utf8') => string;
  writeFileSync: (p: URL, s: string) => void;
};
const GOLDEN = new URL('../__fixtures__/book.bits.xml', import.meta.url);
// @ts-expect-error -- Node's process: the package compiles without @types/node.
const UPDATE = (globalThis.process as { env: Record<string, string | undefined> }).env.UPDATE_GOLDEN === '1';

const names = (e: XmlElement): string[] => e.children.filter((c): c is XmlElement => typeof c !== 'string').map((c) => c.name);

describe('bitsDocument', () => {
  it('writes the fixture book as the golden file says', async () => {
    const r = await writeBook();
    if (UPDATE || !existsSync(GOLDEN)) writeFileSync(GOLDEN, r.xml);
    expect(r.xml).toBe(readFileSync(GOLDEN, 'utf8'));
    expect(r.warnings).toEqual([]);
    expect(r.assets.map((a) => a.path)).toEqual(['fig-sensors.svg']);
    expect(r.references.map((w) => w.id)).toEqual(['obanor2008', 'viruega2011']);
  });

  it('writes book-meta from the front matter', async () => {
    const r = await writeBook();
    const root = parseXml(r.xml);
    expect(root.name).toBe('book');
    expect(root.attrs).toMatchObject({ 'dtd-version': '2.2', 'xml:lang': 'en' });
    expect(names(root)).toEqual(['book-meta', 'front-matter', 'book-body', 'book-back']);
    const meta = all(root, 'book-meta')[0]!;
    expect(names(meta)).toEqual(['book-title-group', 'contrib-group', 'pub-date', 'isbn', 'isbn', 'publisher', 'edition', 'permissions', 'abstract', 'kwd-group']);
    expect(text(all(meta, 'book-title')[0]!)).toBe('Wet Leaves');
    expect(all(meta, 'contrib').map((c) => [c.attrs['contrib-type'], text(all(c, 'surname')[0]!)])).toEqual([['author', 'Ruiz'], ['author', 'Pérez'], ['editor', 'Gil']]);
    expect(all(meta, 'isbn').map((i) => [text(i), i.attrs['publication-format']])).toEqual([['978-0-306-40615-7', undefined], ['978-1-4028-9462-6', 'electronic']]);
    expect(text(all(meta, 'ali:license_ref')[0]!)).toBe('https://creativecommons.org/licenses/by/4.0/');
    expect(r.book).toMatchObject({ title: 'Wet Leaves', publisher: 'Example Field Press', date: '2026-11-02', edition: 'Second edition' });
  });

  it('writes the ISBN of each version and the collection, and checks them', async () => {
    const config = {
      ...BOOK_CONFIG,
      production: { versions: [{ id: 'pb', name: 'Paperback', isbn: '978-0-306-40615-8', binding: 'perfect' }], collection: { name: 'Field Guides', isbn: '978-1-4028-9462-6' } },
    } as never;
    const r = await writeBook({}, { config });
    const root = parseXml(r.xml);
    expect(names(root)[0]).toBe('collection-meta');
    expect(all(all(root, 'book-meta')[0]!, 'isbn').map((i) => i.attrs['content-type'])).toEqual([undefined, undefined, 'Paperback']);
    expect(r.warnings.map((w) => [w.code, w.message])).toEqual([['isbnInvalid', '"978-0-306-40615-8" is not a valid ISBN']]);
  });

  it('writes the preface and the contents as front matter', async () => {
    const root = parseXml((await writeBook()).xml);
    const front = all(root, 'front-matter')[0]!;
    expect(names(front)).toEqual(['preface', 'toc']);
    const toc = child(front, 'toc')!;
    const entries = all(toc, 'toc-entry');
    expect(entries.map((e) => text(child(e, 'title')!))).toEqual(['Water and light', 'Leaf wetness', 'Temperature', 'Air', 'Spores in the air']);
    expect(entries.map((e) => child(e, 'nav-pointer')!.attrs.rid)).toEqual(['part-I', 'ch-wetness', 'ch-temperature', 'part-II', 'ch-air']);
    // The preface's note in the preface's own back.
    expect(all(child(front, 'preface')!, 'fn')).toHaveLength(1);
  });

  it('nests the chapters in their parts, each with its label, notes and parts', async () => {
    const root = parseXml((await writeBook()).xml);
    const body = all(root, 'book-body')[0]!;
    const parts = body.children.filter((c): c is XmlElement => typeof c !== 'string');
    expect(parts.map((p) => [p.attrs['book-part-type'], p.attrs.id])).toEqual([['part', 'part-I'], ['part', 'part-II']]);
    const chapters = all(body, 'book-part').filter((p) => p.attrs['book-part-type'] === 'chapter');
    expect(chapters.map((c) => text(all(c, 'label')[0]!))).toEqual(['1', '2', '3']);
    expect(chapters.map((c) => c.parent?.parent?.attrs.id)).toEqual(['part-I', 'part-I', 'part-II']);
    // Notes are numbered from 1 in each chapter.
    expect(all(root, 'fn').map((f) => text(child(f, 'label')!))).toEqual(['1', '1', '1']);
    const air = chapters[2]!;
    expect(all(child(air, 'book-part-meta')!, 'abstract')).toHaveLength(1);
    expect(names(child(air, 'back')!)).toEqual(['ack', 'fn-group']);
    // Sections keep their numbers; the chapter's heading is its title.
    expect(all(chapters[0]!, 'sec').map((s) => text(child(s, 'label')!))).toEqual(['1.1', '1.2']);
  });

  it('writes the works cited, the glossary and the index in book-back', async () => {
    const root = parseXml((await writeBook()).xml);
    const back = all(root, 'book-back')[0]!;
    expect(names(back)).toEqual(['ref-list', 'glossary', 'index']);
    expect(all(back, 'term').filter((t) => t.parent?.name === 'def-item').map((t) => t.attrs.id)).toEqual(['gls-dew', 'gls-LWD']);
    // A glossary use links to its entry.
    expect(all(root, 'xref').some((x) => x.attrs.rid === 'gls-dew')).toBe(true);
    const index = child(back, 'index')!;
    const top = index.children.filter((c): c is XmlElement => typeof c !== 'string' && c.name === 'index-entry');
    expect(top.map((e) => text(child(e, 'term')!))).toEqual(['conidia', 'drying front', 'leaf wetness', 'sensors', 'spores', 'temperature', 'terraces']);
    expect(text(child(top[0]!, 'see-entry')!)).toBe('spores');
  });

  it('gives every id once and points every reference and pointer at one', async () => {
    const r = await writeBook();
    const root = parseXml(r.xml);
    const ids: string[] = [];
    const walk = (e: XmlElement) => {
      if (e.attrs.id) ids.push(e.attrs.id);
      for (const c of e.children) if (typeof c !== 'string') walk(c);
    };
    walk(root);
    expect(new Set(ids).size).toBe(ids.length);
    const rids = [...all(root, 'xref'), ...all(root, 'nav-pointer')].flatMap((x) => x.attrs.rid!.split(' '));
    expect(rids.length).toBeGreaterThan(10);
    for (const rid of rids) expect(ids).toContain(rid);
    expect(all(root, 'xref').map((x) => x.attrs['ref-type'])).toEqual(expect.arrayContaining(['bibr', 'fn', 'fig', 'table', 'disp-formula', 'sec']));
    expect(bitsChecks(r.xml)).toEqual([]);
  });

  it('declares the BITS version asked for', async () => {
    const r = await writeBook({ version: '2.1' });
    expect(r.xml).toContain(`"${bitsDoctype('2.1').publicId}"`);
    expect(r.xml).toContain('dtd-version="2.1"');
    expect((await writeBook({ math: 'tex' })).xml).not.toContain('<mml:math');
  });

  it('writes a book of one untitled chapter with what it has', async () => {
    const r = await writeBook({}, { chapters: [{ id: 'one.md', markdown: 'One paragraph, and no front matter.\n' }], title: 'From the bundle' });
    const root = parseXml(r.xml);
    expect(text(all(root, 'book-title')[0]!)).toBe('From the bundle');
    expect(names(root)).toEqual(['book-meta', 'book-body']);
    expect(all(root, 'book-part')[0]!.attrs['book-part-type']).toBe('chapter');
    expect(r.warnings).toEqual([]);
    const untitled = await writeBook({}, { chapters: [{ id: 'one.md', markdown: '# Only\n\nText.\n' }] });
    expect(untitled.warnings.map((w) => w.code)).toEqual(['missingTitle']);
  });

  it('packs the XML and its figures', async () => {
    const r = await writeBook();
    const files = unzipSync(jatsPackage(r, { kind: 'zip', name: 'wet-leaves' }));
    expect(Object.keys(files).sort()).toEqual(['fig-sensors.svg', 'wet-leaves.xml']);
  });
});

describe('bitsChecks', () => {
  it('finds pointers to nothing and a book without a title', () => {
    const xml = '<book><book-meta><book-title-group><book-title/></book-title-group></book-meta><front-matter><toc><toc-entry><title>A</title><nav-pointer rid="nowhere"/></toc-entry></toc></front-matter></book>';
    expect(bitsChecks(xml).map((w) => w.code)).toEqual(['xmlInvalid', 'missingTitle']);
  });
});
