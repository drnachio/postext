// The braille writer (#1977): a book's chapters, read by the engine parser,
// set on braille pages of the configured size and written as a BRF file.
// Runs where the engine runs: no Node built-ins.

import { brailleToPef, type PefOptions } from './pef.js';
import type { BraillePefResult } from './types.js';
import { resolveBrailleConfig } from '../defaults/output/braille.js';
import { extractFrontmatter, metadataText } from '../parse/frontmatter.js';
import { formNumberStyle } from '../parse/formFields.js';
import { CHIP_PLACEHOLDER, withoutChips } from '../parse/inlineFormatting.js';
import { parseInlineSnippetSpans } from '../parse/inlineSnippet.js';
import type { ContentBlock, InlineSpan } from '../parse/types.js';
import { resolveAllConfig, resolvedLocale } from '../pipeline/config.js';
import { codeParseOptions } from '../pipeline/code/codeBlocks.js';
import { diagramsOf } from '../defaults/resources/diagrams.js';
import { withFigureWords } from '../pipeline/resources/figureWords.js';
import { figurePlacementOf, withGfmResources } from '../pipeline/resources/gfmResources.js';
import type { Resource } from '../types.js';
import { buildTree } from '../word/semantic/blocks.js';
import { parseChapter } from '../word/semantic/chapter.js';
import { bookNumbers } from '../word/semantic/engineNumbers.js';
import { brailleAscii } from './cells.js';
import { citedKey, printedCitations } from './citations.js';
import { CODE_TABLES } from './codes.js';
import type { BrailleContext } from './context.js';
import { spanFormulas } from './inline.js';
import { brailleFormulas } from './math.js';
import { BraillePager } from './pager.js';
import { placedResources } from './placed.js';
import { translateText, type TranslateReport } from './translate.js';
import type { BrailleDocumentOptions, BrailleResult, BrailleWarning } from './types.js';
import { BrailleWalk } from './walk.js';

/** A heading's title in a reference to it, without its chips, as in print. */
const plain = (b: ContentBlock): string => (b.text.includes(CHIP_PLACEHOLDER) ? withoutChips(b.text) : b.text).replace(/[\u2028￼]/g, ' ').replace(/\s+/g, ' ').trim();

/** Pages as a BRF file: Braille ASCII, CR LF line ends, a form feed after
 *  each page. */
export function brfOf(pages: readonly (readonly string[])[]): string {
  return pages.map((lines) => lines.map((l) => brailleAscii(l).replace(/ +$/, '')).join('\r\n') + '\r\n\f').join('');
}

/** A character as a warning names it: itself, or its code when it shows
 *  nothing. One that prints nothing (a variation selector, a direction
 *  mark) has no name: leaving it out loses nothing. */
function shownCharacter(ch: string): string | undefined {
  if (/\p{Default_Ignorable_Code_Point}/u.test(ch)) return undefined;
  if (!/[\p{Cc}\p{Co}\p{Cs}\p{Z}\u2800\ufff9-\ufffb]/u.test(ch)) return `"${ch}"`;
  return `U+${ch.codePointAt(0)!.toString(16).toUpperCase().padStart(4, '0')}`;
}

/** Counts of the characters each warning names, reported once a book. */
function tally(): { add(ch: string): void; text(): string; size: number } {
  const seen = new Map<string, number>();
  return {
    add: (ch) => {
      const name = shownCharacter(ch);
      if (name) seen.set(name, (seen.get(name) ?? 0) + 1);
    },
    text: () => [...seen].slice(0, 12).map(([name, n]) => `${name} ×${n}`).join(', ') + (seen.size > 12 ? ', …' : ''),
    get size() {
      return seen.size;
    },
  };
}

/** Write the book in braille. */
export async function renderToBrf(options: BrailleDocumentOptions): Promise<BrailleResult> {
  const config = options.config ?? {};
  const lang = options.lang ?? config.locale ?? 'en';
  const settings = resolveBrailleConfig({ ...config.braille, ...options.braille }, lang);
  const table = CODE_TABLES[settings.code];
  const warnings: BrailleWarning[] = [];
  const warned = new Set<string>();
  const warn = (code: BrailleWarning['code'], message: string) => {
    if (warned.has(message)) return;
    warned.add(message);
    warnings.push({ code, message });
  };
  if (settings.grade === 2 && settings.code !== 'ueb') {
    warn('gradeUnavailable', `Grade 2 is written for UEB only: the ${settings.code} text is uncontracted (grade 1)`);
    settings.grade = 1;
  }
  const untranslated = tally();
  const borrowed = tally();
  const accents = tally();
  const report: TranslateReport = { untranslated: untranslated.add, borrowed: borrowed.add, accent: accents.add };

  const resolved = resolveAllConfig(config);
  const parseOptions = codeParseOptions(resolved) ?? {};
  let parsed = options.chapters.map((c) => parseChapter(c, parseOptions));
  const resources: Resource[] = [...(options.resources ?? [])];
  // The resources that Markdown makes: its tables, its images and its
  // diagrams.
  for (const pc of parsed) {
    for (const r of withGfmResources(pc.blocks, options.resources, diagramsOf(resolved).resourceType, figurePlacementOf(resolved))) {
      if (!resources.some((x) => x.id === r.id)) resources.push(r);
    }
  }
  // The citations and the lists of works as the print writes them (#2797).
  // A book that names no language is in the one asked for.
  const named = config.locale?.trim() || config.bodyText?.hyphenation?.locale?.trim();
  // The words that a figure gives its resource are those of its chapter.
  const worded = parsed.map((pc) => withFigureWords(resources, pc.blocks));
  const cited = await printedCitations(parsed, resolved, worded, resources, named ? resolvedLocale(resolved) : lang);
  if (cited) parsed = parsed.map((pc, i) => ({ ...pc, blocks: cited.chapters[i]! }));
  const numbers = bookNumbers(parsed, config, resolved, resources);
  const byId = new Map(resources.map((r) => [r.id, r]));
  const placement = placedResources(parsed, resolved, byId, numbers.resourceTypes);

  // Every formula, written before the pages are set.
  const formulas: { tex: string; display: boolean }[] = [];
  const snippet = (md: string | undefined) => {
    if (md && md.includes('$')) spanFormulas(parseInlineSnippetSpans(md), formulas);
  };
  const headingTitles = new Map<string, string>();
  const placed = new Set([...placement.after.values()].flat());
  for (const pc of parsed) {
    for (const b of pc.blocks) {
      if (b.type === 'resourceBlock') placed.add(b.resourceId ?? '');
      if (b.type === 'mathDisplay' && b.tex) formulas.push({ tex: b.tex, display: true });
      spanFormulas(b.spans, formulas);
      if (b.type === 'heading' && b.attrs?.id && !headingTitles.has(b.attrs.id)) headingTitles.set(b.attrs.id, plain(b));
      snippet(b.containerAttrs?.title);
    }
  }
  for (const r of new Set([resources, ...worded].flat())) {
    snippet(r.caption);
    snippet(r.altText);
    if (placed.has(r.id)) snippet(r.note);
    for (const row of r.table?.model.rows ?? []) for (const c of row) snippet(c.content);
  }
  const translate = { table, grade: settings.grade, report };
  const math = await brailleFormulas({
    formulas, mathCode: settings.mathCode, table, report,
    fallback: (tex, why) => warn('mathFallback', `Formulas are written as their TeX where Nemeth could not be written (${why}), e.g. ${tex.slice(0, 60)}`),
  });

  const meta = (extractFrontmatter(options.chapters[0]?.markdown ?? '').metadata ?? {}) as Record<string, unknown>;
  const pager = new BraillePager(settings.cellsPerLine, settings.linesPerPage, table);
  const ctx: BrailleContext = {
    settings, table, translate, pager, math, numbers, resolved, metadata: meta,
    resources: byId, placed: placement, resourceList: resources, headingTitles,
    citedCaptions: new Map(),
    citedNotes: new Map(),
    fieldNumbers: formNumberStyle(config.pdfGeneration?.forms, lang),
    chapter: { index: 0, headingNumbers: [], notes: new Map(), defs: new Map() },
    warn,
  };

  // The title page: the title and the author, centered.
  const title = metadataText(meta.title, lang) ?? options.title ?? '';
  const author = metadataText(meta.author, lang);
  if (title) {
    pager.centered(translateText(title, translate));
    if (author) {
      pager.push('');
      pager.centered(translateText(author, translate));
    }
    pager.newPage();
  }

  /** The captions or the notes that cite, in the words of a chapter. */
  const citedIn = (all: Map<string, InlineSpan[]> | undefined, own: readonly Resource[], word: 'caption' | 'note') =>
    new Map(own.flatMap((r) => {
      const spans = all?.get(citedKey(r.id, r[word] ?? ''));
      return spans ? [[r.id, spans] as const] : [];
    }));
  parsed.forEach((pc, ci) => {
    ctx.resources = new Map(worded[ci]!.map((r) => [r.id, r]));
    ctx.citedCaptions = citedIn(cited?.captions, worded[ci]!, 'caption');
    ctx.citedNotes = citedIn(cited?.notes, worded[ci]!, 'note');
    const defs = new Map<string, ContentBlock>();
    for (const b of pc.blocks) if (b.footnoteDef !== undefined && !defs.has(b.footnoteDef)) defs.set(b.footnoteDef, b);
    ctx.chapter = { index: ci, headingNumbers: numbers.headings[ci] ?? [], notes: new Map(), defs };
    pager.newPage();
    const walk = new BrailleWalk(ctx);
    walk.setBlocks(pc.blocks);
    walk.nodes(buildTree(pc.blocks));
    walk.notes();
  });

  if (untranslated.size) warn('untranslated', `Characters with no braille in the ${settings.code} code were left out: ${untranslated.text()}`);
  if (borrowed.size) warn('borrowedSign', `Signs the ${settings.code} code lacks were written with their UEB sign: ${borrowed.text()}`);
  if (accents.size) warn('accentDropped', `Accented letters the ${settings.code} code has no cell for were written without the accent: ${accents.text()}`);
  const pages = pager.finish();
  return { brf: brfOf(pages), pages, settings, warnings, title: title || options.chapters[0]?.id || 'book', lang };
}

/** PEF directly from the book, without requiring the caller to handle cells. */
export async function renderToPef(options: BrailleDocumentOptions, pef: PefOptions = {}): Promise<BraillePefResult> {
  const result = await renderToBrf(options);
  const { warnings, settings, title, lang } = result;
  return { pef: brailleToPef(result, pef), pageCount: result.pages.length, warnings, settings, title, lang };
}
