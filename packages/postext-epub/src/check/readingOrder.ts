// The reading order of the reflowable EPUB, checked (#2414): what a
// reading system reads, in the order the reflowable rendition writes it
// (reflowable/walk.ts), with the two defects print layouts hand on:
//
//   - a box, a figure, a table or a margin note set between two parts of
//     one sentence: on paper the eye skips it; on a phone, and to a screen
//     reader, it cuts the paragraph in two;
//   - a heading that skips levels (a level-1 heading followed by a level-3
//     one): the EPUB renumbers it to keep its outline whole (#2083), so it
//     no longer says what the author wrote.

import type { VDTDocument } from 'postext';
import type { FileModel, Node, ParagraphNode } from '../reflowable/model.js';
import { plainText } from '../reflowable/inline.js';
import { docLanguage, walkBook } from '../reflowable/walk.js';

/** A defect of the reflowable reading order. */
export type EpubReadingOrderIssue =
  | {
    /** A heading whose level is more than one below the heading before
     *  it in the same content document. */
    kind: 'headingSkip';
    /** Index of the chapter document in the list given. */
    doc: number;
    /** Source offset of the heading in that document's Markdown (`VDTBlock.sourceStart`). */
    sourceStart?: number;
    /** The level before and the heading's own. */
    from: number;
    to: number;
    /** The heading's words. */
    text: string;
  }
  | {
    /** Something read between two parts of one sentence. */
    kind: 'interruptedParagraph';
    doc: number;
    /** Source offset of what interrupts (the first of them), else of the
     *  text it cuts off. */
    sourceStart?: number;
    /** What it is. */
    interruption: 'box' | 'figure' | 'table' | 'marginNote';
    /** The end of the text before and the start of the text after. */
    before: string;
    after: string;
  };

/** Options of {@link epubReadingOrderIssues}. */
export interface EpubReadingOrderOptions {
  /** The book's language (default: its first document's). */
  language?: string;
}

const isPlainParagraph = (n: Node): n is ParagraphNode =>
  n.k === 'p' && !n.gloss && !n.marginGloss && !(n.cls ?? []).some((c) => c.startsWith('pt-index') || c === 'pt-heading-meta');

function interruptionOf(n: Node): 'box' | 'figure' | 'table' | 'marginNote' | undefined {
  if (n.k === 'callout') return n.frame === undefined ? 'box' : undefined;
  if (n.k === 'figure') return 'figure';
  if (n.k === 'table') return 'table';
  if (n.k === 'p' && n.marginGloss) return 'marginNote';
  return undefined;
}

/** Sentence-final marks, a colon (it introduces what follows) and the
 *  closing quotes and brackets that may follow them. */
const ENDED = /[.!?…:;。．！？؟۔।॥｡：；][\s"'”’»」』）)\]‏‎]*$/u;
/** Text that goes on a sentence: a lower-case letter, a mark that only
 *  continues one, or (in a script without case) any letter. */
const GOES_ON = /^[\s"'“‘«「『（(]*(?:\p{Ll}|[,;:)\]、，；）]|\p{Lo})/u;

const tail = (text: string): string => (text.length > 40 ? `…${text.slice(-40).trimStart()}` : text);
const head = (text: string): string => (text.length > 40 ? `${text.slice(0, 40).trimEnd()}…` : text);

function checkFile(file: FileModel, sources: WeakMap<Node, number>, out: EpubReadingOrderIssue[]): void {
  const doc = file.doc;
  const at = (n: Node) => sources.get(n);
  // Headings, in reading order, inside boxes too.
  let last = 0;
  const headings = (nodes: readonly Node[]): void => {
    for (const n of nodes) {
      if (n.k === 'h') {
        const clamped = n.cls?.find((c) => /^pt-hl-\d$/.test(c));
        const level = clamped ? Number(clamped.slice(6)) : n.level;
        if (last > 0 && level > last + 1 && !n.cls?.includes('pt-part-title')) {
          const src = at(n);
          out.push({ kind: 'headingSkip', doc, ...(src !== undefined ? { sourceStart: src } : {}), from: last, to: level, text: plainText(n.inl) });
        }
        last = level;
      } else if (n.k === 'callout') headings(n.children);
    }
  };
  headings(file.nodes);
  // What stands between two parts of one sentence.
  const nodes = file.nodes;
  for (let i = 0; i < nodes.length; i++) {
    const first = nodes[i]!;
    if (!isPlainParagraph(first)) continue;
    let j = i + 1;
    while (j < nodes.length && interruptionOf(nodes[j]!)) j++;
    const next = nodes[j];
    if (j === i + 1 || !next || !isPlainParagraph(next)) continue;
    const before = plainText(first.inl);
    const after = plainText(next.inl);
    if (!before || !after || ENDED.test(before) || !GOES_ON.test(after)) continue;
    // A placed resource keeps no source of its own: the text it cuts off.
    const src = at(nodes[i + 1]!) ?? at(next);
    out.push({ kind: 'interruptedParagraph', doc, ...(src !== undefined ? { sourceStart: src } : {}), interruption: interruptionOf(nodes[i + 1]!)!, before: tail(before), after: head(after) });
    i = j - 1;
  }
}

/**
 * The reading-order defects of `docs` (a book's print chain, one document
 * per chapter, as `renderToEpub` takes it) in a reflowable EPUB (#2414):
 * boxes, figures, tables and margin notes read between two parts of one
 * sentence, and headings that skip levels. Each carries the chapter
 * document and the source offset in its Markdown.
 */
export function epubReadingOrderIssues(docs: readonly VDTDocument[], options: EpubReadingOrderOptions = {}): EpubReadingOrderIssue[] {
  const first = docs[0];
  if (!first) return [];
  const book = walkBook(docs, { language: options.language ?? docLanguage(first.config, 'en') });
  const out: EpubReadingOrderIssue[] = [];
  for (const file of book.files) checkFile(file, book.sources, out);
  return out;
}
