// The BITS writer (#2005): a book as BITS XML, the Book Interchange Tag
// Suite NLM keeps beside JATS (university presses, NCBI Bookshelf). The
// chapters are read and written as the JATS writer reads and writes an
// article's text; around them, `book-meta` from the first chapter's front
// matter, the front matter chapters, one `book-part` per part and chapter,
// and the book's references, glossary and index in `book-back`.

import { readArticle } from '../../article/parse.js';
import { bookGlossarySeed, glossaryCarryAfter } from '../../glossary/carry.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';
import type { ContentBlock } from '../../parse/types.js';
import { codeParseOptions } from '../../pipeline/code/codeBlocks.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { buildTree } from '../../word/semantic/blocks.js';
import { parseChapter, type ParsedChapter } from '../../word/semantic/chapter.js';
import { refList } from '../back/references.js';
import { resourceXml } from '../body/figures.js';
import { blockInline, Flow } from '../body/flow.js';
import { writeParts, type ArticlePart } from '../body/parts.js';
import { warner, type JatsContext } from '../context.js';
import { prepareJats } from '../prepare.js';
import { prettyXml } from '../pretty.js';
import type { JatsResult, JatsWarning } from '../types.js';
import { el, esc } from '../xml.js';
import { bitsChecks } from './checks.js';
import { BITS_JATS, bitsDoctypeDeclaration } from './doctype.js';
import { glossaryXml, indexXml, planGlossary, planIndexTargets, tocXml, type TocEntry } from './lists.js';
import { bookMetaXml, collectionMetaXml, readBookMeta } from './meta.js';
import { bookPieces, type BitsPiece } from './structure.js';
import type { BitsDocumentOptions, BitsResult } from './types.js';

interface Written {
  body: string;
  back: string;
  abstract?: string;
  transAbstracts: { lang: string; xml: string }[];
}

/** A piece's text, its notes and its parts (abstract, acknowledgments). */
function writePiece(ctx: JatsContext, p: BitsPiece): Written {
  ctx.chapter = p.chapter;
  ctx.noteBase = ctx.notes.length;
  const parts: ArticlePart[] = [];
  const flow = new Flow(ctx, { parts: (name, node) => parts.push({ name, node }) });
  flow.nodes(p.nodes);
  // Resources cited from a note or an abstract, where they cannot stand.
  for (const id of ctx.referenced) if (!ctx.placed.has(id) && !ctx.blockResources.has(id)) flow.append(resourceXml(ctx, id));
  const body = flow.finish();
  const w = writeParts(ctx, parts);
  const notes = ctx.notes.slice(ctx.noteBase).map((n) => el('fn', { id: n.xmlId }, el('label', undefined, esc(n.label)) + el('p', undefined, n.xml ?? '')));
  const fns = [...w.notes, ...notes];
  const back = w.back + w.sections + (fns.length ? el('fn-group', undefined, fns.join('')) : '');
  return { body, back, ...(w.abstract !== undefined ? { abstract: w.abstract } : {}), transAbstracts: w.transAbstracts };
}

const metaXml = (title: string, w: Written, label?: string): string => {
  const group = title || label ? el('title-group', undefined, (label ? el('label', undefined, esc(label)) : '') + (title ? el('title', undefined, title) : '')) : '';
  const abstract = w.abstract !== undefined ? el('abstract', undefined, w.abstract) : '';
  const trans = w.transAbstracts.map((t) => el('trans-abstract', { 'xml:lang': t.lang }, t.xml)).join('');
  return group || abstract ? el('book-part-meta', undefined, group + abstract + trans) : '';
};

/** Write the book as BITS XML, with the figures' files it names. */
export async function bitsDocument(options: BitsDocumentOptions): Promise<BitsResult> {
  const s = options.bits ?? {};
  const version = s.version ?? '2.2';
  const settings: BitsResult['settings'] = {
    version, math: s.math ?? 'mathml+tex', references: s.references ?? 'both', figureFormat: s.figureFormat ?? 'original', assetDir: s.assetDir ?? '',
  };
  const jats: JatsResult['settings'] = {
    tagSet: 'publishing', version: BITS_JATS[version], profile: 'none',
    math: settings.math, references: settings.references, figureFormat: settings.figureFormat, assetDir: settings.assetDir,
  };
  const warnings: JatsWarning[] = [];
  const warn = warner(warnings);
  const book = resolveAllConfig(options.config);
  // The glossary's entries are the whole book's; first uses run on from
  // chapter to chapter.
  let carry = bookGlossarySeed(options.chapters.map((c) => c.markdown));
  const entries = carry?.entries ?? [];
  const parsed: ParsedChapter[] = options.chapters.map((c) => {
    const pc = parseChapter(c, codeParseOptions(book, undefined, carry) ?? {});
    carry = glossaryCarryAfter(c.markdown.slice(pc.offset), book, carry) ?? carry;
    return pc;
  });

  const metadata = (extractFrontmatter(options.chapters[0]?.markdown ?? '').metadata ?? {}) as Record<string, unknown>;
  const read = readArticle(metadata);
  for (const issue of read.issues) warn('articleMetadata', issue.message, issue.path);
  const article = read.article;
  const lang = options.lang ?? article?.lang ?? options.config.locale ?? 'en';
  const ctx = await prepareJats({ options: { ...options, jats }, parsed, resolved: book, settings: jats, warnings, warn, article, lang });
  const meta = readBookMeta(metadata, options.config, lang, options.title);

  const numbered = (h: ContentBlock) => !!ctx.sections.get(h)?.number;
  const pieces = bookPieces(parsed.map((pc) => buildTree(pc.blocks)), numbered);
  const marks = planIndexTargets(ctx, parsed.map((pc) => pc.blocks));
  const glossaryIds = planGlossary(ctx, entries);

  // The id and title of a piece's heading.
  const idOf = (p: BitsPiece): string => (p.heading && ctx.sections.get(p.heading)?.xmlId) || ctx.ids.fresh(p.part ? (p.part.containerAttrs?.id ?? ['part', p.part.containerAttrs?.number?.trim()].filter(Boolean).join('-')) : 'chapter');
  const titleOf = (p: BitsPiece): string => {
    if (p.part) return esc(p.part.containerAttrs?.title?.trim() ?? '');
    if (!p.heading) return '';
    ctx.chapter = p.chapter;
    return blockInline(ctx, p.heading);
  };
  const plainTitle = (p: BitsPiece): string => (p.part ? p.part.containerAttrs?.title?.trim() ?? '' : p.heading ? ctx.sections.get(p.heading)?.title ?? p.heading.text.trim() : '');
  const labelOf = (p: BitsPiece): string | undefined => (p.part ? p.part.containerAttrs?.number?.trim() || undefined : p.heading ? ctx.sections.get(p.heading)?.number : undefined);

  // The front matter: the contents, the named parts (preface, foreword,
  // dedication) and the other chapters before the text. The contents are
  // written once the body has given its entries.
  const front: (string | BitsPiece)[] = [];
  for (const p of pieces.filter((x) => x.matter === 'front' || (x.list === 'toc' && x.matter === 'body'))) {
    if (p.list === 'toc') { front.push(p); continue; }
    if (p.list) continue;
    const id = idOf(p);
    const title = titleOf(p);
    const w = writePiece(ctx, p);
    const name = p.named ?? 'front-matter-part';
    front.push(el(name, { id }, metaXml(title, w) + (w.body ? el('named-book-part-body', undefined, w.body) : '') + (w.back ? el('back', undefined, w.back) : '')));
  }

  // The body: chapters inside the part before them, but the unnumbered
  // ones after the last numbered chapter (an afterword, appendices).
  const body = pieces.filter((p) => p.matter === 'body' && !p.list);
  let lastMain = -1;
  body.forEach((p, i) => { if (p.kind === 'part' || (p.heading && numbered(p.heading))) lastMain = i; });
  const top: string[] = [];
  const toc: TocEntry[] = [];
  let part: { open: string; meta: string; w: Written; children: string[]; entry: TocEntry } | undefined;
  const closePart = () => {
    if (!part) return;
    const inner = part.w.body + part.children.join('');
    top.push(`${part.open}${part.meta}${inner ? el('body', undefined, inner) : ''}${part.w.back ? el('back', undefined, part.w.back) : ''}</book-part>`);
    part = undefined;
  };
  body.forEach((p, i) => {
    const id = idOf(p);
    const title = titleOf(p);
    const label = labelOf(p);
    const entry: TocEntry = { rid: id, ...(label ? { label } : {}), title: plainTitle(p), children: [] };
    const w = writePiece(ctx, p);
    if (p.kind === 'part') {
      closePart();
      part = { open: `<book-part id="${id}" book-part-type="part">`, meta: metaXml(title, w, label), w, children: [], entry };
      toc.push(entry);
      return;
    }
    const xml = el('book-part', { id, 'book-part-type': 'chapter' }, metaXml(title, w, label) + (w.body ? el('body', undefined, w.body) : '') + (w.back ? el('back', undefined, w.back) : ''));
    const trailing = i > lastMain;
    if (part && !trailing) {
      part.children.push(xml);
      if (entry.title) part.entry.children.push(entry);
    } else {
      closePart();
      top.push(xml);
      if (entry.title) toc.push(entry);
    }
  });
  closePart();

  const frontXml = front.map((f) => {
    if (typeof f === 'string') return f;
    const xml = tocXml(ctx, toc, plainTitle(f) || undefined);
    return f.heading && xml ? xml.replace('<toc>', `<toc id="${idOf(f)}">`) : xml;
  }).filter(Boolean);

  // The back: the works cited, the glossary, the index.
  const listed = (list: string) => pieces.find((p) => p.list === list && p.matter !== 'body');
  const bib = listed('bibliography');
  let refs = refList(ctx);
  if (refs && bib?.heading) {
    // The title the book prints over its works.
    const at = refs.indexOf('</title>') + '</title>'.length;
    refs = `<ref-list id="${idOf(bib)}">${el('title', undefined, esc(plainTitle(bib)))}${refs.slice(at)}`;
  }
  const gloss = listed('glossary');
  const glossary = glossaryXml(ctx, entries, glossaryIds, gloss?.heading ? plainTitle(gloss) : undefined, gloss?.heading ? idOf(gloss) : undefined);
  const written = new Set<string>();
  for (const m of (frontXml.join('') + top.join('')).matchAll(/ id="([^"]+)"/g)) written.add(m[1]!);
  const titles = new Map<string, { title: string; id?: string }>();
  for (const p of pieces) {
    if (p.list !== 'index' || !p.heading) continue;
    const name = p.listBlock?.directiveAttrs?.index?.trim() ?? '';
    if (!titles.has(name)) titles.set(name, { title: plainTitle(p), id: idOf(p) });
  }
  const index = indexXml(ctx, marks, written, titles);
  const back = refs + glossary + index;

  const root = el('book', {
    'dtd-version': version, 'xml:lang': lang,
    'xmlns:mml': 'http://www.w3.org/1998/Math/MathML', 'xmlns:xlink': 'http://www.w3.org/1999/xlink', 'xmlns:ali': 'http://www.niso.org/schemas/ali/1.0/',
  }, collectionMetaXml(meta) + bookMetaXml(ctx, meta, article)
    + (frontXml.length ? el('front-matter', undefined, frontXml.join('')) : '')
    + (top.length ? el('book-body', undefined, top.join('')) : '')
    + (back ? el('book-back', undefined, back) : ''));
  const xml = `<?xml version="1.0" encoding="UTF-8"?>\n${bitsDoctypeDeclaration(version)}\n${prettyXml(root)}\n`;
  for (const w of bitsChecks(xml)) warn(w.code, w.message, w.path);
  return {
    xml, assets: ctx.files.all().filter((a) => ctx.placed.has(a.resourceId)), warnings, settings, book: meta,
    references: ctx.citations?.works().map((w) => w.item) ?? [],
  };
}
