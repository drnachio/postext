// The JATS writer (#1964) on the fixture article: the golden file, the
// tag sets' differences, the settings and the warnings.

import { describe, expect, it } from 'vitest';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import * as fs from 'node:fs';
import { parseXml, all, child, text } from '../checks/dom.js';
import { writeArticle } from './write.js';
import { ARTICLE_MD } from '../__fixtures__/article.js';

const { existsSync, readFileSync, writeFileSync } = fs as {
  existsSync: (p: URL) => boolean;
  readFileSync: (p: URL, e: 'utf8') => string;
  writeFileSync: (p: URL, s: string) => void;
};
const GOLDEN = new URL('../__fixtures__/article.publishing.xml', import.meta.url);
// @ts-expect-error -- Node's process: the package compiles without @types/node.
const UPDATE = (globalThis.process as { env: Record<string, string | undefined> }).env.UPDATE_GOLDEN === '1';

describe('jatsDocument', () => {
  it('writes the fixture article as the golden file says', async () => {
    const r = await writeArticle();
    if (UPDATE || !existsSync(GOLDEN)) writeFileSync(GOLDEN, r.xml);
    expect(r.xml).toBe(readFileSync(GOLDEN, 'utf8'));
    expect(r.warnings).toEqual([]);
    expect(r.assets.map((a) => [a.path, a.mediaType])).toEqual([['fig-sensors.svg', 'image/svg+xml']]);
  });

  it('writes the front, the body and the back in the DTD\'s order', async () => {
    const root = parseXml((await writeArticle()).xml);
    expect(root.attrs).toMatchObject({ 'article-type': 'research-article', 'dtd-version': '1.4', 'xml:lang': 'en' });
    const meta = all(root, 'article-meta')[0]!;
    const order = meta.children.filter((c) => typeof c !== 'string').map((c) => (c as { name: string }).name);
    expect(order).toEqual(['article-id', 'article-categories', 'title-group', 'contrib-group', 'author-notes', 'pub-date', 'pub-date', 'volume', 'issue', 'fpage', 'lpage', 'history', 'permissions', 'abstract', 'kwd-group', 'funding-group']);
    const contribs = all(meta, 'contrib');
    expect(contribs).toHaveLength(3);
    expect(all(contribs[0]!, 'role').map((r) => r.attrs['vocab-term-identifier'])).toContain('https://credit.niso.org/contributor-roles/conceptualization/');
    expect(text(child(contribs[2]!, 'contrib-id')!)).toBe('https://orcid.org/0000-0002-1694-233X');
    expect(all(meta, 'aff').map((a) => child(a, 'country')?.attrs.country)).toEqual(['ES', 'PT']);
    expect(text(all(meta, 'ali:license_ref')[0]!)).toBe('https://creativecommons.org/licenses/by/4.0/');
    const secs = all(root, 'body')[0]!.children.filter((c) => typeof c !== 'string') as { attrs: Record<string, string> }[];
    expect(secs.map((s) => s.attrs['sec-type'])).toEqual(['intro', 'methods', 'results', 'discussion']);
    const back = all(root, 'back')[0]!.children.filter((c) => typeof c !== 'string').map((c) => (c as { name: string }).name);
    expect(back).toEqual(['ack', 'sec', 'sec', 'fn-group', 'ref-list']);
  });

  it('nests lists as the Markdown does', async () => {
    const root = parseXml((await writeArticle()).xml);
    const list = all(root, 'list')[0]!;
    const items = list.children.filter((c) => typeof c !== 'string');
    expect(items).toHaveLength(3);
    expect(all(list, 'list')).toHaveLength(1);
  });

  it('points every cross-reference at an element the file has', async () => {
    const root = parseXml((await writeArticle()).xml);
    const ids = new Set<string>();
    const walk = (e: ReturnType<typeof parseXml>) => {
      if (e.attrs.id) ids.add(e.attrs.id);
      for (const c of e.children) if (typeof c !== 'string') walk(c);
    };
    walk(root);
    const xrefs = all(root, 'xref');
    expect(xrefs.map((x) => x.attrs['ref-type'])).toEqual(expect.arrayContaining(['aff', 'corresp', 'bibr', 'fn', 'fig', 'table', 'disp-formula']));
    for (const x of xrefs) for (const rid of x.attrs.rid!.split(' ')) expect(ids.has(rid)).toBe(true);
  });

  it('writes formulas as MathML and TeX, or one of them', async () => {
    const both = parseXml((await writeArticle()).xml);
    expect(all(both, 'alternatives').length).toBeGreaterThan(0);
    const tex = await writeArticle({ math: 'tex' });
    expect(tex.xml).not.toContain('<mml:math');
    expect(tex.warnings.map((w) => w.code)).toContain('mathTexOnly');
    const mml = await writeArticle({ math: 'mathml' });
    expect(mml.xml).not.toContain('<tex-math');
    // PMC's tex-math is a whole LaTeX document.
    expect((await writeArticle({ profile: 'pmc' })).xml).toContain('\\documentclass[12pt]{minimal}');
  });

  it('writes the references structured, as printed or both', async () => {
    const element = await writeArticle({ references: 'element' });
    expect(element.xml).not.toContain('<mixed-citation');
    const mixed = await writeArticle({ references: 'mixed' });
    expect(mixed.xml).not.toContain('<element-citation');
    expect(mixed.warnings.map((w) => w.code)).toContain('referenceUnstructured');
    expect(element.references.map((r) => r.id)).toEqual(['obanor2008', 'viruega2011']);
  });

  it('declares the tag set and version asked for', async () => {
    const v13 = await writeArticle({ version: '1.3', tagSet: 'archiving' });
    expect(v13.xml).toContain('"-//NLM//DTD JATS (Z39.96) Journal Archiving and Interchange DTD with MathML3 v1.3 20210610//EN"');
    expect(v13.xml).toContain('dtd-version="1.3"');
    const authoring = parseXml((await writeArticle({ tagSet: 'authoring' })).xml);
    expect(all(authoring, 'journal-meta')).toHaveLength(0);
    expect(all(authoring, 'tex-math')).toHaveLength(0);
    // Notes stay where they are cited; the back holds no sections.
    expect(all(all(authoring, 'p').find((p) => child(p, 'fn'))!, 'fn')).toHaveLength(1);
    expect(all(all(authoring, 'back')[0]!, 'sec')).toHaveLength(0);
  });

  it('writes SciELO\'s affiliations', async () => {
    const r = await writeArticle({ profile: 'scielo' });
    const aff = all(parseXml(r.xml), 'aff')[0]!;
    expect(all(aff, 'institution').map((i) => i.attrs['content-type'])).toEqual(['original', 'orgname', 'orgdiv1']);
    expect(r.warnings).toEqual([]);
  });

  it('names PMC\'s rules the article breaks', async () => {
    const r = await writeArticle({ profile: 'pmc' });
    // An SVG figure is not a graphic PMC takes.
    expect(r.warnings.filter((w) => w.code === 'pmcRule').map((w) => w.message)).toEqual(['The graphic "fig-sensors.svg" is not a TIFF, JPEG, PNG or EPS file']);
  });

  it('writes the figures in the folder asked for', async () => {
    const r = await writeArticle({ assetDir: 'figures' });
    expect(r.assets[0]!.path).toBe('figures/fig-sensors.svg');
    expect(r.xml).toContain('xlink:href="figures/fig-sensors.svg"');
  });

  it('writes an article with no metadata, and says so', async () => {
    const r = await writeArticle({}, '# A note\n\nOne paragraph.\n');
    expect(r.warnings.map((w) => w.code)).toEqual(expect.arrayContaining(['noArticleMetadata']));
    expect(r.xml).toContain('<article-title>A note</article-title>');
    expect(r.xml).toContain('<pub-date-not-available/>');
  });

  it('writes no section for a heading with nothing under it', async () => {
    const r = await writeArticle({}, ARTICLE_MD.replace(/\n*$/, '\n\n## References\n\n:::bibliography\n:::\n'));
    expect(r.xml).not.toMatch(/<title>References<\/title><\/sec>/);
    expect(r.xml).not.toMatch(/<sec[^>]*>(<label>[^<]*<\/label>)?<title>References<\/title>\s*<\/sec>/);
  });
});
