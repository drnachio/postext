// Where a JATS warning comes from in the book (#2006). The writer and the
// checks name a front matter path (`article.authors.1.orcid`), an element
// path of the XML (`article/front/article-meta/contrib-group/contrib[2]`),
// a resource or reference id, or nothing. A front matter path, and an
// element of the article's front, lead to the field's line in the first
// chapter's YAML; an element of the body to the text its id (a figure's
// resource, a reference's citation key, a heading's `{#id}`) or its
// section's title is written with.

import { frontmatterRange } from '../../book/frontmatter.js';
import type { JatsWarning, XmlElement } from 'postext/jats';
import { frontmatterFieldRange } from './yamlField.js';
import type { JatsChapter } from './jatsInputs.js';

export interface JatsSourceTarget {
  chapterId: string;
  /** Its position among the chapters written (not always the book's). */
  chapterIndex: number;
  /** Chapter offsets of what to select. */
  start: number;
  end: number;
  /** 1-based line in the chapter. */
  line: number;
  /** The front matter path, when the warning is about a field. */
  field?: string;
}

const kids = (e: XmlElement): XmlElement[] => e.children.filter((c): c is XmlElement => typeof c !== 'string');
const textOf = (e: XmlElement): string => e.children.map((c) => (typeof c === 'string' ? c : textOf(c))).join('');

/** The element an element path (`pathOf`) names under `root`. */
export function elementAt(root: XmlElement, path: string): XmlElement | null {
  const segs = path.split('/');
  const head = /^([\w:.-]+)(?:\[(\d+)\])?$/.exec(segs[0] ?? '');
  if (!head || head[1] !== root.name) return null;
  let cur = root;
  for (const seg of segs.slice(1)) {
    const m = /^([\w:.-]+)(?:\[(\d+)\])?$/.exec(seg);
    if (!m) return null;
    const same = kids(cur).filter((c) => c.name === m[1]);
    const next = same[m[2] ? Number(m[2]) - 1 : 0];
    if (!next) return null;
    cur = next;
  }
  return cur;
}

const all = (e: XmlElement, name: string): XmlElement[] => kids(e).flatMap((c) => [...(c.name === name ? [c] : []), ...all(c, name)]);
const ancestors = (e: XmlElement): XmlElement[] => {
  const out: XmlElement[] = [];
  for (let n: XmlElement | undefined = e; n; n = n.parent) out.push(n);
  return out;
};

/** The front matter path an element of the front stands for. */
export function frontFieldOf(e: XmlElement): string | null {
  const chain = ancestors(e);
  const names = chain.map((n) => n.name);
  const front = chain.find((n) => n.name === 'front' || n.name === 'book-meta' || n.name === 'collection-meta');
  if (!front) return names.length === 2 && (e.name === 'article' || e.name === 'book') ? `${e.name === 'book' ? '' : 'article.type'}` : null;
  if (front.name !== 'front') return '';
  const meta = all(front, 'article-meta')[0];
  const contrib = chain.find((n) => n.name === 'contrib');
  if (contrib && meta) {
    const i = all(meta, 'contrib').indexOf(contrib);
    const sub = names.includes('contrib-id') ? '.orcid' : names.includes('email') ? '.email' : names.includes('name') ? '.name' : '';
    return i >= 0 ? `article.authors.${i}${sub}` : 'article.authors';
  }
  const aff = chain.find((n) => n.name === 'aff');
  if (aff && meta) {
    const i = all(meta, 'aff').indexOf(aff);
    return i >= 0 ? `article.affiliations.${i}` : 'article.affiliations';
  }
  if (names.includes('journal-meta')) return names.includes('issn') ? 'article.journal.issn' : 'article.journal';
  if (names.includes('pub-date') || names.includes('history')) return 'article.dates';
  if (names.includes('permissions')) return names.includes('copyright-statement') || names.includes('copyright-holder') ? 'article.copyright' : 'article.license';
  if (names.includes('funding-group')) return 'article.funding';
  if (names.includes('kwd-group')) return 'article.keywords';
  if (names.includes('article-id')) return 'article.doi';
  if (e.name === 'article-meta' || e.name === 'front') return 'article';
  return 'article';
}

const escape = (s: string): string => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Where `needle` is first written in the chapters' text (front matter
 *  left out), as a token (`fig-1`, not `fig-10`), or as plain text. */
function findInText(chapters: readonly JatsChapter[], needle: string, token: boolean): { index: number; start: number; end: number } | null {
  if (!needle) return null;
  const re = token ? new RegExp(`(?<![\\w-])${escape(needle)}(?![\\w-])`) : new RegExp(escape(needle));
  for (let index = 0; index < chapters.length; index++) {
    const md = chapters[index]!.markdown;
    const from = frontmatterRange(md)?.end ?? 0;
    const m = re.exec(md.slice(from));
    if (m) return { index, start: from + m.index, end: from + m.index + m[0].length };
  }
  return null;
}

/** The heading line whose text is `title`. */
function findHeading(chapters: readonly JatsChapter[], title: string): { index: number; start: number; end: number } | null {
  const t = title.replace(/\s+/g, ' ').trim();
  if (!t) return null;
  const re = new RegExp(`^#{1,6}[ \\t]+${escape(t).replace(/ /g, '\\s+')}`, 'm');
  for (let index = 0; index < chapters.length; index++) {
    const m = re.exec(chapters[index]!.markdown);
    if (m) return { index, start: m.index, end: m.index + m[0].length };
  }
  return null;
}

const lineAt = (md: string, offset: number): number => md.slice(0, offset).split('\n').length;

/** Where the warning comes from; null when it names nothing in the book. */
export function jatsWarningTarget(w: JatsWarning, chapters: readonly JatsChapter[], root: XmlElement | null): JatsSourceTarget | null {
  const first = chapters[0];
  if (!first) return null;
  const at = (hit: { index: number; start: number; end: number } | null, field?: string): JatsSourceTarget | null => {
    if (!hit) return null;
    const ch = chapters[hit.index]!;
    return { chapterId: ch.id, chapterIndex: hit.index, start: hit.start, end: hit.end, line: lineAt(ch.markdown, hit.start), ...(field !== undefined ? { field } : {}) };
  };
  const fieldTarget = (field: string) => {
    const r = frontmatterFieldRange(first.markdown, field);
    return r ? at({ index: 0, ...r }, field) : null;
  };
  const path = w.path ?? '';
  if (path === 'article' || path.startsWith('article.')) return fieldTarget(path);
  if (path.includes('/') && root) {
    const e = elementAt(root, path);
    if (!e) return null;
    const field = frontFieldOf(e);
    if (field !== null) return fieldTarget(field);
    for (const n of ancestors(e)) {
      const id = n.attrs.id;
      const hit = id ? findInText(chapters, id, true) : null;
      if (hit) return at(hit);
      if (n.name === 'sec' || n.name === 'book-part') {
        const title = kids(n).find((c) => c.name === 'title') ?? all(n, 'title')[0];
        const heading = title ? findHeading(chapters, textOf(title)) : null;
        if (heading) return at(heading);
      }
    }
    return null;
  }
  if (!path) return w.code === 'noArticleMetadata' || w.code === 'missingTitle' ? fieldTarget('article') : null;
  // A resource or reference id, a citation key, a formula's TeX.
  return at(findInText(chapters, path, /^[\w:.-]+$/.test(path)));
}
