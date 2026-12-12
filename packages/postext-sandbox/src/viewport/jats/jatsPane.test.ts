// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { PostextConfig } from 'postext';
import { parseXml } from 'postext/jats';
import { DEFAULT_LABELS } from '../../types/defaultLabels.js';
import { buildJats } from './jatsBuild.js';
import { chapterArticle, isArticleBook, jatsSpec } from './jatsInputs.js';
import { JatsRendered } from './JatsRendered.js';
import { jatsCheckWarnings } from './checksWarnings.js';
import { elementAt, frontFieldOf, jatsWarningTarget } from './warningTarget.js';
import { frontmatterFieldRange } from './yamlField.js';

const readFileSync = readFile as (path: URL, encoding: 'utf8') => string;

// The research article of the JATS writer's tests (#1964).
const ARTICLE = readFileSync(new URL('../../../../postext/src/jats/__fixtures__/article.md', import.meta.url), 'utf8');
const config = { locale: 'en' } as unknown as PostextConfig;
const lineOf = (md: string, text: string): number => md.slice(0, md.indexOf(text)).split('\n').length;

describe('JATS tab (#2006)', () => {
  it('writes the open chapter as a JATS article', async () => {
    const chapters = [{ id: 'c1', markdown: ARTICLE }];
    expect(isArticleBook(chapters)).toBe(true);
    const built = await buildJats(jatsSpec('', chapters, 'chapter', 'c1'), config, [], 'en');
    expect(built.kind).toBe('jats');
    expect(built.xml).toContain('<!DOCTYPE article');
    expect(built.xml).toContain('<article-title>Leaf wetness and spore release in a terraced olive grove</article-title>');
    expect(built.xml).toContain('https://orcid.org/0000-0001-5109-3700');
  });

  it('writes the whole book in BITS when asked', async () => {
    const chapters = [{ id: 'c1', markdown: ARTICLE }, { id: 'c2', markdown: '# Appendix\n\nMore text.\n' }];
    const built = await buildJats(jatsSpec('', chapters, 'book', 'c2'), config, [], 'en');
    expect(built.kind).toBe('bits');
    expect(built.xml).toContain('<book ');
    expect(built.xml).toContain('Appendix');
  });

  it('gives a later chapter the first chapter\'s front matter', () => {
    const chapters = [{ id: 'c1', markdown: ARTICLE }, { id: 'c2', markdown: '# Appendix\n' }];
    const article = chapterArticle(chapters, 'c2');
    expect(article.map((c) => c.id)).toEqual(['c1', 'c2']);
    expect(article[0]!.markdown.startsWith('---\ntitle:')).toBe(true);
    expect(article[0]!.markdown.trimEnd().endsWith('---')).toBe(true);
    expect(chapterArticle(chapters, 'c1')).toEqual([{ id: 'c1', markdown: ARTICLE }]);
    expect(isArticleBook([{ id: 'x', markdown: '# Plain\n' }])).toBe(false);
  });

  it('draws the title, the authors with their affiliations and the abstract', async () => {
    const built = await buildJats(jatsSpec('', [{ id: 'c1', markdown: ARTICLE }], 'chapter', 'c1'), config, [], 'en');
    const html = renderToStaticMarkup(createElement(JatsRendered, { root: parseXml(built.xml), labels: DEFAULT_LABELS }));
    expect(html).toContain('<h1>Leaf wetness and spore release in a terraced olive grove</h1>');
    expect(html).toMatch(/Ana Ruiz<\/span><sup>1 \*<\/sup>, <span>Luis Pérez<\/span><sup>1,2<\/sup>/);
    expect(html).toContain('Department of Plant Biology, Institute of Agroecology, Granada, Spain');
    expect(html).not.toContain('ror.org');
    expect(html).toMatch(/<h2 class="jats-h2">Abstract<\/h2><p>Leaf wetness controls when fungal spores/);
    expect(html).toContain('Journal of Mediterranean Field Ecology. 12(3): 181–190');
    expect(html).toMatch(/<h2 class="jats-h2">[^<]*Introduction<\/h2>/);
    expect(html).toContain('<h2 class="jats-h2">References</h2>');
  });

  it('links each problem to the line it comes from', async () => {
    const bad = ARTICLE.replace('0000-0001-5109-3700', '0000-0001-5109-3701');
    const chapters = [{ id: 'c1', markdown: bad }];
    const built = await buildJats(jatsSpec('', chapters, 'article', 'c1'), config, [], 'en');
    const orcid = built.warnings.findIndex((w) => w.code === 'articleMetadata' && w.path === 'article.authors.1.orcid');
    expect(orcid).toBeGreaterThanOrEqual(0);
    expect(built.targets[orcid]).toMatchObject({ chapterId: 'c1', field: 'article.authors.1.orcid', line: lineOf(bad, 'orcid: 0000-0001-5109-3701') });
    // A cross-reference to a figure the book lacks: the line that cites it.
    const ref = built.warnings.findIndex((w) => w.code === 'refUnresolved' && w.path === 'fig-sensors');
    expect(built.targets[ref]).toMatchObject({ chapterId: 'c1', line: lineOf(bad, 'fig-sensors') });
    // The Checks panel lists the JATS problems at those lines, without the
    // metadata ones the engine lists already.
    const checks = jatsCheckWarnings(built, chapters);
    expect(checks.some((w) => w.payload.kind === 'jatsCheck' && w.payload.code === 'articleMetadata')).toBe(false);
    const row = checks.find((w) => w.payload.kind === 'jatsCheck' && w.payload.path === 'fig-sensors');
    expect(row).toMatchObject({ chapterId: 'c1', chapterIndex: 0, chapterLine: lineOf(bad, 'fig-sensors'), payload: { group: 'references' } });
  });

  it('maps an element of the front to its front matter field', () => {
    const xml = readFileSync(new URL('../../../../postext/src/jats/__fixtures__/article.publishing.xml', import.meta.url), 'utf8');
    const root = parseXml(xml);
    const contrib = elementAt(root, 'article/front/article-meta/contrib-group/contrib[2]');
    expect(contrib && frontFieldOf(contrib)).toBe('article.authors.1');
    const aff = elementAt(root, 'article/front/article-meta/contrib-group/aff[2]');
    expect(aff && frontFieldOf(aff)).toBe('article.affiliations.1');
    const t = jatsWarningTarget({ code: 'pmcRule', message: 'x', path: 'article/front/article-meta/contrib-group/aff[2]' }, [{ id: 'c1', markdown: ARTICLE }], root);
    expect(t).toMatchObject({ field: 'article.affiliations.1', line: lineOf(ARTICLE, '- { id: a2') });
    // A section of the body: its heading's `{#id}`.
    const sec = jatsWarningTarget({ code: 'xmlInvalid', message: 'x', path: 'article/body/sec[2]' }, [{ id: 'c1', markdown: ARTICLE }], root);
    expect(sec).toMatchObject({ line: lineOf(ARTICLE, '## Methods') });
  });

  it('finds a field in the front matter by its path', () => {
    const md = '---\ntitle: T\narticle:\n  journal:\n    title: J\n    issn: { print: 1 }\n  authors:\n    - name: A\n      orcid: 1\n    - name: B\n      orcid: 2\n---\nText\n';
    const line = (path: string) => {
      const r = frontmatterFieldRange(md, path);
      return r ? md.slice(0, r.start).split('\n').length : null;
    };
    expect(line('article.authors.1.orcid')).toBe(11);
    expect(line('article.authors.0')).toBe(8);
    expect(line('article.journal.issn.print')).toBe(6);
    // Past what is written: the deepest part found.
    expect(line('article.journal.publisher')).toBe(4);
    expect(line('nothing')).toBe(1);
    expect(frontmatterFieldRange('No front matter', 'article')).toBeNull();
  });
});
