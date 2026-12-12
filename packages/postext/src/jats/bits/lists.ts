// The lists a book prints from what its text marks (#2005): the contents
// (`toc`, an entry per part and chapter pointing to it), the index
// (`index`, its entries from the `:index` marks, each pointing to the
// paragraph or section the mark is in) and the glossary (`glossary`, a
// definition list of the `:::terms` entries, which `:gls` uses link to).

import { entryKind, entryList, headwordOf, sortKeyOf } from '../../glossary/entries.js';
import { GLOSSARY_INDEX, glossaryAnchorId } from '../../glossary/uses.js';
import { parseInlineSnippetSpans } from '../../parse/inlineSnippet.js';
import type { ContentBlock, IndexMark } from '../../parse/types.js';
import type { GlossaryEntry } from '../../types/structure/glossary.js';
import { langTitle } from '../back/references.js';
import { inlineXml } from '../body/inline.js';
import type { JatsContext } from '../context.js';
import { el, esc } from '../xml.js';

export const TOC_TITLES: Record<string, string> = {
  en: 'Contents', es: 'Índice', pt: 'Sumário', fr: 'Table des matières', de: 'Inhalt', it: 'Indice', ca: 'Índex',
};
const INDEX_TITLES: Record<string, string> = {
  en: 'Index', es: 'Índice analítico', pt: 'Índice remissivo', fr: 'Index', de: 'Register', it: 'Indice analitico', ca: 'Índex analític',
};
const GLOSSARY_TITLES: Record<string, Record<string, string>> = {
  main: { en: 'Glossary', es: 'Glosario', pt: 'Glossário', fr: 'Glossaire', de: 'Glossar', it: 'Glossario', ca: 'Glossari' },
  abbreviations: { en: 'Abbreviations', es: 'Abreviaturas', pt: 'Abreviaturas', fr: 'Abréviations', de: 'Abkürzungen', it: 'Abbreviazioni', ca: 'Abreviatures' },
  symbols: { en: 'Symbols', es: 'Símbolos', pt: 'Símbolos', fr: 'Symboles', de: 'Symbole', it: 'Simboli', ca: 'Símbols' },
};

const titleGroup = (name: string, title: string): string => el(name, undefined, el('title', undefined, esc(title)));

/** One entry of the contents. */
export interface TocEntry {
  rid: string;
  label?: string;
  title: string;
  children: TocEntry[];
}

/** `<toc>`, or '' when the book has no part or chapter to list. */
export function tocXml(ctx: JatsContext, entries: readonly TocEntry[], title?: string): string {
  if (!entries.length) return '';
  const entry = (e: TocEntry): string => el('toc-entry', undefined,
    (e.label ? el('label', undefined, esc(e.label)) : '') + el('title', undefined, esc(e.title)) + el('nav-pointer', { rid: e.rid }) + e.children.map(entry).join(''));
  return el('toc', undefined, titleGroup('toc-title-group', title ?? langTitle(TOC_TITLES, ctx.lang)) + entries.map(entry).join(''));
}

/** The `target` of every block that holds index marks: a section's id,
 *  or a new `target` at the start of a paragraph, a list item or a
 *  quotation. */
export function planIndexTargets(ctx: JatsContext, blocks: readonly ContentBlock[][]): { mark: IndexMark; rid?: string }[] {
  const marks: { mark: IndexMark; rid?: string }[] = [];
  ctx.indexTargets = new Map();
  let n = 0;
  for (const list of blocks) {
    for (const b of list) {
      if (!b.indexMarks?.length) continue;
      let rid: string | undefined;
      if (b.type === 'heading') rid = ctx.sections.get(b)?.xmlId;
      else if (b.type === 'paragraph' || b.type === 'listItem' || b.type === 'blockquote') {
        rid = ctx.ids.fresh(`idx${++n}`);
        ctx.indexTargets.set(b, rid);
      }
      for (const mark of b.indexMarks) marks.push({ mark, ...(rid ? { rid } : {}) });
    }
  }
  return marks;
}

interface Entry {
  term: string;
  sort: string;
  rids: string[];
  see: string[];
  seeAlso: string[];
  children: Map<string, Entry>;
}

/** The `index` of each index the marks name (`index="names"`), its title
 *  from the chapter that prints it. Pointers go only to ids in `written`. */
export function indexXml(ctx: JatsContext, marks: readonly { mark: IndexMark; rid?: string }[], written: ReadonlySet<string>, titles: ReadonlyMap<string, { title: string; id?: string }>): string {
  const indexes = new Map<string, Map<string, Entry>>();
  let unplaced = 0;
  for (const { mark, rid } of marks) {
    // The glossary's own marks (its pages): the glossary lists them.
    if (!mark.path.length || mark.index === GLOSSARY_INDEX) continue;
    let level = indexes.get(mark.index);
    if (!level) indexes.set(mark.index, (level = new Map()));
    let entry: Entry | undefined;
    mark.path.forEach((term, i) => {
      let e = level!.get(term);
      const last = i === mark.path.length - 1;
      if (!e) level!.set(term, (e = { term, sort: term, rids: [], see: [], seeAlso: [], children: new Map() }));
      if (last && (mark.sort ?? mark.yomi)) e.sort = (mark.yomi ?? mark.sort)!;
      entry = e;
      level = e.children;
    });
    if (!entry) continue;
    const e = entry as Entry;
    if (mark.see) e.see.push(mark.see);
    if (mark.seeAlso) e.seeAlso.push(mark.seeAlso);
    if (!mark.see) {
      if (rid && written.has(rid)) { if (!e.rids.includes(rid)) e.rids.push(rid); } else unplaced++;
    }
  }
  if (unplaced) ctx.warn('indexMarkUnplaced', `${unplaced} index mark${unplaced === 1 ? ' is' : 's are'} in text the BITS file cannot point to (a caption, a box heading): ${unplaced === 1 ? 'its entry has' : 'their entries have'} no pointer`);
  const collator = new Intl.Collator(ctx.lang, { sensitivity: 'base', numeric: true });
  const write = (level: Map<string, Entry>): string => [...level.values()]
    .sort((a, b) => collator.compare(a.sort, b.sort))
    .map((e) => {
      const inner = write(e.children);
      if (!e.rids.length && !e.see.length && !e.seeAlso.length && !inner) return '';
      return el('index-entry', undefined, el('term', undefined, esc(e.term))
        + e.rids.map((rid) => el('nav-pointer', { rid })).join('')
        + [...new Set(e.see)].map((s) => el('see-entry', undefined, esc(s))).join('')
        + [...new Set(e.seeAlso)].map((s) => el('see-also-entry', undefined, esc(s))).join('')
        + inner);
    }).join('');
  return [...indexes.entries()].sort(([a], [b]) => (a === '' ? -1 : b === '' ? 1 : a.localeCompare(b))).map(([name, level]) => {
    const entries = write(level);
    if (!entries) return '';
    const own = titles.get(name);
    return el('index', { id: own?.id, 'index-type': name || undefined }, titleGroup('index-title-group', own?.title ?? langTitle(INDEX_TITLES, ctx.lang)) + entries);
  }).join('');
}

/** Give each glossary entry its term's id, so the uses link to it. */
export function planGlossary(ctx: JatsContext, entries: readonly GlossaryEntry[]): Map<string, string> {
  const ids = new Map<string, string>();
  for (const e of entries) {
    const id = ctx.ids.fresh(glossaryAnchorId(e.id));
    ids.set(e.id, id);
    if (!ctx.anchors.has(glossaryAnchorId(e.id))) ctx.anchors.set(glossaryAnchorId(e.id), id);
  }
  return ids;
}

const inline = (ctx: JatsContext, markdown: string): string => inlineXml(ctx, { spans: parseInlineSnippetSpans(markdown) });

/** `<glossary>`: a definition list per list (`main`, `abbreviations`,
 *  `symbols`), nested under one title when there are several. */
export function glossaryXml(ctx: JatsContext, entries: readonly GlossaryEntry[], ids: ReadonlyMap<string, string>, title?: string, id?: string): string {
  if (!entries.length) return '';
  const lists = new Map<string, GlossaryEntry[]>();
  for (const e of entries) {
    const name = entryList(e);
    if (!lists.has(name)) lists.set(name, []);
    lists.get(name)!.push(e);
  }
  const collator = new Intl.Collator(ctx.lang, { sensitivity: 'base', numeric: true });
  const defList = (name: string, list: GlossaryEntry[]): string => {
    const sorted = name === 'symbols' ? list : [...list].sort((a, b) => collator.compare(sortKeyOf(a), sortKeyOf(b)));
    return el('def-list', undefined, sorted.map((e) => {
      const kind = entryKind(e);
      const parts = [kind === 'acronym' ? e.long : undefined, e.description, kind === 'symbol' && e.unit ? `(${e.unit})` : undefined].filter((x): x is string => !!x);
      const def = parts.length ? el('def', undefined, el('p', undefined, inline(ctx, parts.join('. ')))) : '';
      return el('def-item', undefined, el('term', { id: ids.get(e.id) }, inline(ctx, headwordOf(e))) + def);
    }).join(''));
  };
  const titled = (name: string): string => langTitle(GLOSSARY_TITLES[name] ?? { en: name }, ctx.lang);
  if (lists.size === 1) {
    const [name, list] = [...lists.entries()][0]!;
    return el('glossary', { id }, el('title', undefined, esc(title ?? titled(name))) + defList(name, list));
  }
  // The main list under the glossary's own title, the others under theirs.
  const inner = [...lists.entries()].map(([name, list]) => el('glossary', undefined, (name === 'main' ? '' : el('title', undefined, esc(titled(name)))) + defList(name, list))).join('');
  return el('glossary', { id }, el('title', undefined, esc(title ?? titled('main'))) + inner);
}
