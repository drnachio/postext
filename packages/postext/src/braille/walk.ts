// The chapters' blocks set on braille pages (#1977), in the formats of
// BANA's Braille Formats (2016) for the basic structures: a centered
// heading for level 1, cell-5 and cell-7 headings below it, paragraphs
// 3-1, lists 1-3 with blank lines around them, poetry 1-3, displayed
// formulas 5-7, boxes between box lines, transcriber's notes 7-5 for what
// has no text of its own (a picture), and tables in the listed format.

import { parseInlineSnippetSpans } from '../parse/inlineSnippet.js';
import type { ContentBlock, InlineSpan } from '../parse/types.js';
import type { Resource } from '../types.js';
import type { Node } from '../word/semantic/blocks.js';
import { BLANK, cell } from './cells.js';
import { citedSnippet, noteOptions } from './citations.js';
import type { BrailleContext } from './context.js';
import { chipSpans, hasChipWords, noteNumber, refText, snippetCells, spansCells } from './inline.js';
import { formulaKey } from './math.js';
import { partIsDrawn, partWords } from './parts.js';
import { warnDesign } from './placed.js';
import { translateText } from './translate.js';
import { BIBLIOGRAPHY_STYLE_ID } from '../pipeline/references/citations.js';
import { resourceRefLabel } from '../word/semantic/engineNumbers.js';

const NO_MUSIC = 'A music score is left out: music braille is not written here';

type Kind = 'list' | 'quote' | 'other';

/** A column's heading before each of its cells: as it is written, or read
 *  when it holds a chip, whose words it then has. */
function columnHead(head: string | undefined): string | InlineSpan[] {
  if (!head) return '';
  const text = head.replace(/\s+/g, ' ').trim();
  if (!/:(?:chip|conum)\[/.test(text)) return `${text}: `;
  const spans = parseInlineSnippetSpans(text);
  return spans.some(hasChipWords) ? [...spans, { text: ': ', bold: false, italic: false }] : `${text}: `;
}

/** The walk of one chapter's tree. */
export class BrailleWalk {
  /** The kind of the block set last, for the blank lines around lists
   *  and quotations. */
  private last: Kind = 'other';
  /** Ordered list counters, by depth. */
  private counters: number[] = [];

  constructor(private readonly ctx: BrailleContext) {}

  private enter(kind: Kind): void {
    const { pager } = this.ctx;
    if (kind !== this.last && (kind !== 'other' || this.last !== 'other')) pager.blank();
    if (kind !== 'list') this.counters = [];
    this.last = kind;
  }

  nodes(nodes: readonly Node[]): void {
    for (const n of nodes) {
      if ('block' in n) {
        if (n.block.footnoteDef !== undefined) continue;
        this.block(n.block);
        this.placed(n.block);
      } else {
        this.container(n.container, n.children);
        if (n.end) this.placed(n.end);
      }
    }
  }

  /** The resources that the print places from a reference in `b`, or in
   *  the box that it closes. */
  private placed(b: ContentBlock): void {
    for (const id of this.ctx.placed.after.get(b) ?? []) this.resource(id);
  }

  private container(b: ContentBlock, children: Node[]): void {
    const { pager } = this.ctx;
    if (b.containerName === 'callout') {
      // A box: a line of dots 2356 above, of dots 1245 below.
      this.enter('other');
      pager.blank();
      pager.rule(cell('2356'));
      const title = b.containerAttrs?.title;
      if (title) pager.block(snippetCells(this.ctx, title), 5, 5);
      this.last = 'other';
      this.nodes(children);
      this.enter('other');
      pager.rule(cell('1245'));
      pager.blank();
      return;
    }
    if (b.containerName === 'part') return this.part(b, children);
    if (b.containerAttrs?.style === BIBLIOGRAPHY_STYLE_ID) return this.works(children);
    warnDesign(b, this.ctx.resolved, this.ctx.resources, this.ctx.warn);
    // Exercises, columns, composed pages: their content in order.
    this.nodes(children);
  }

  /** Whether the blocks are inside a part. */
  private inPart = false;

  /** The number and the title that the page of a part shows, each on its
   *  line as its design has them, and its content. A part inside another
   *  has no page. */
  private part(b: ContentBlock, children: Node[]): void {
    const { ctx } = this;
    const { pager } = ctx;
    const outer = this.inPart;
    if (!outer && partIsDrawn(b, ctx.resolved)) {
      warnDesign(b, ctx.resolved, ctx.resources, ctx.warn);
      const words = partWords(b, ctx.resolved, ctx.metadata);
      this.titleLines(words.flatMap(({ text, marked }) => pager.centeredLines(marked ? snippetCells(ctx, text) : translateText(text, ctx.translate))));
    }
    this.inPart = true;
    this.nodes(children);
    this.inPart = outer;
  }

  /** The lines of a title of the first level, with a line of the text under
   *  it on their page. */
  private titleLines(lines: readonly string[]): void {
    if (lines.length === 0) return;
    const { pager } = this.ctx;
    this.enter('other');
    pager.keep(lines.length + 3);
    pager.blank();
    for (const l of lines) pager.push(l);
    pager.blank();
  }

  /** A list of works: its title as a cell-5 heading, each work at cell 1
   *  with its runovers at cell 3, its label before it. */
  private works(children: readonly Node[]): void {
    const { ctx } = this;
    this.enter('other');
    for (const n of children) {
      if (!('block' in n)) continue;
      const b = n.block;
      if (b.bibEntry === undefined) {
        const title = translateText(b.text, ctx.translate);
        if (title) this.titleLine(title, 5);
        continue;
      }
      this.enter('list');
      ctx.pager.block(spansCells(ctx, b.spans), 1, 3);
    }
  }

  block(b: ContentBlock): void {
    const { ctx } = this;
    const { pager } = ctx;
    if (b.footnoteDef !== undefined) return;
    switch (b.type) {
      case 'heading':
        this.heading(b);
        return;
      case 'paragraph':
        if (b.verse) return this.verse(b);
        this.enter('other');
        pager.block(spansCells(ctx, b.spans), 3, 1);
        return;
      case 'blockquote':
        this.enter('quote');
        pager.block(spansCells(ctx, b.spans), 3, 3);
        return;
      case 'listItem':
        return this.listItem(b);
      case 'mathDisplay': {
        this.enter('other');
        const cells = ctx.math.get(formulaKey(b.tex ?? '', true)) ?? '';
        if (cells) pager.block(cells, 5, 7);
        return;
      }
      case 'code': {
        this.enter('other');
        pager.blank();
        const lines = b.code?.lines ?? b.text.split('\n');
        for (const line of lines) {
          const cells = translateText(line, { ...ctx.translate, grade: 1 });
          if (cells) pager.block(cells, 1, 3);
          else pager.push('');
        }
        pager.blank();
        return;
      }
      case 'resourceBlock':
        if (b.figure?.labels.length) ctx.warn('skipped', 'The labels on a picture are left out of the braille edition');
        if (!ctx.placed.repeated.has(b)) this.resource(b.resourceId ?? '');
        return;
      case 'score':
        ctx.warn('skipped', NO_MUSIC);
        return;
      case 'directive':
        return this.directive(b);
      default:
        return;
    }
  }

  private heading(b: ContentBlock): void {
    const { ctx } = this;
    const { pager } = ctx;
    warnDesign(b, ctx.resolved, ctx.resources, ctx.warn);
    const level = b.level ?? 1;
    const index = ctx.chapter.headingNumbers.length ? this.headingIndex(b) : -1;
    const number = index >= 0 ? ctx.chapter.headingNumbers[index] : undefined;
    const prefix = number && !b.numberIsTitle ? `${number} ` : number ?? '';
    const cells = spansCells(ctx, b.spans, prefix);
    if (!cells) return;
    this.enter('other');
    this.counters = [];
    if (level === 1) this.titleLines(pager.centeredLines(cells));
    else this.titleLine(cells, level === 2 ? 5 : 7);
  }

  /** A title from cell `at`, with a line of what follows it on its page. */
  private titleLine(cells: string, at: number): void {
    const { pager } = this.ctx;
    pager.keep(pager.measure(cells, at, at) + 2);
    pager.blank();
    pager.block(cells, at, at);
  }

  private blocksIndex: Map<ContentBlock, number> | undefined;
  setBlocks(blocks: readonly ContentBlock[]): void {
    this.blocksIndex = new Map(blocks.map((b, i) => [b, i]));
  }
  private headingIndex(b: ContentBlock): number {
    return this.blocksIndex?.get(b) ?? -1;
  }

  private verse(b: ContentBlock): void {
    const { ctx } = this;
    this.enter('other');
    ctx.pager.blank();
    // The numbers of its notes, its references and the words of its chips
    // in their place; a poem's emphasis is not written.
    const words = (s: InlineSpan): string => {
      if (s.footnote) return `(${noteNumber(ctx, s.footnote.id)})`;
      if (s.ref) return refText(ctx, s);
      return hasChipWords(s) ? chipSpans(ctx, s).map((w) => w.text).join('') : s.text;
    };
    const text = b.spans.some((s) => s.footnote || s.ref || hasChipWords(s)) ? b.spans.map(words).join('') : b.text;
    for (const line of text.split('\n')) {
      const cells = translateText(line.replace(/\t/g, ' '), ctx.translate);
      if (cells) ctx.pager.block(cells, 1, 3);
    }
    ctx.pager.blank();
  }

  private listItem(b: ContentBlock): void {
    const { ctx } = this;
    const depth = Math.max(1, b.depth ?? 1);
    this.enter('list');
    this.counters.length = depth;
    let mark = '';
    if (b.listKind === 'ordered') {
      const prev = this.counters[depth - 1];
      const n = prev === undefined ? (b.startNumber ?? 1) : prev + 1;
      this.counters[depth - 1] = n;
      mark = translateText(`${n}.`, ctx.translate);
    } else if (b.listKind === 'task') {
      mark = translateText(b.checked ? '[x]' : '[ ]', ctx.translate);
    } else {
      mark = ctx.table.bullet;
    }
    const body = spansCells(ctx, b.spans);
    const first = 1 + 2 * (depth - 1);
    ctx.pager.block(mark + BLANK + body, first, first + 2);
  }

  private resource(id: string): void {
    const { ctx } = this;
    const r = ctx.resources.get(id);
    if (!r) return;
    const label = ctx.numbers.resources[r.id]?.number ? resourceRefLabel({ resourceId: r.id, style: 'full' }, ctx.numbers, ctx.resourceList, ctx.resolved) : '';
    const caption = [label, r.caption ?? ''].filter(Boolean).join(': ');
    const cited = ctx.citedCaptions.get(r.id) ?? citedSnippet(r.caption);
    this.enter('other');
    if (r.kind === 'table' && r.table) {
      return this.table(r, cited ? spansCells(ctx, cited, label && `${label}: `) : caption && snippetCells(ctx, caption));
    }
    // A picture: its caption and description in a transcriber's note.
    const words = [caption, r.altText ?? ''].filter((t) => t.trim()).join('. ');
    const note = this.noteCells(r);
    if (r.kind === 'score') ctx.warn('skipped', NO_MUSIC);
    else if (!words) ctx.warn('skipped', `The picture "${r.id}" has no caption and no description: braille has no words for it`);
    if (!words && !note) return;
    const { table } = ctx;
    ctx.pager.blank();
    if (words) {
      const alt = r.altText?.trim() ? parseInlineSnippetSpans(`. ${r.altText}`) : [];
      const cells = cited ? spansCells(ctx, [...cited, ...alt], label && `${label}: `) : snippetCells(ctx, words);
      ctx.pager.block(table.noteOpen + cells + table.noteClose, 7, 5);
    }
    if (note) ctx.pager.block(note, 7, 5);
    ctx.pager.blank();
  }

  /** The note printed under a figure or a table (#2801): it follows the
   *  caption, so the listed rows of a table do not come between them. */
  private noteCells(r: Resource): string {
    const { ctx } = this;
    if (!r.note?.trim()) return '';
    const inline = noteOptions(ctx.resolved);
    return spansCells(ctx, ctx.citedNotes.get(r.id) ?? citedSnippet(r.note, undefined, inline) ?? parseInlineSnippetSpans(r.note, inline));
  }

  /** A table in the listed format: each row's first cell at cell 1, the
   *  others under it at cell 3, each after its column's heading. */
  private table(r: Resource, caption: string): void {
    const { ctx } = this;
    const { pager } = ctx;
    const model = r.table!.model;
    const heads = model.headerRowCount ?? (model.rows[0]?.every((c) => c.isHeader) ? 1 : 0);
    const header = heads > 0 ? model.rows[heads - 1]!.map((c) => c.content) : [];
    pager.blank();
    const pictured = (c: (typeof model.rows)[number][number]): boolean => !c.hiddenBy && !!ctx.resources.get(c.image?.resourceId ?? '')?.altText?.trim();
    if (model.rows.some((row) => row.some(pictured))) {
      ctx.warn('skipped', 'The pictures in the cells of a table are left out of the braille edition');
    }
    if (caption) pager.block(caption, 5, 5);
    const note = this.noteCells(r);
    if (note) pager.block(note, 7, 5);
    for (const row of model.rows.slice(heads)) {
      const cells = row.filter((c) => !c.hiddenBy);
      if (cells.length === 0) continue;
      pager.block(snippetCells(ctx, cells[0]!.content), 1, 5);
      cells.slice(1).forEach((c, i) => {
        const text = snippetCells(ctx, c.content, columnHead(header[i + 1]));
        if (text) pager.block(text, 3, 5);
      });
    }
    pager.blank();
  }

  private directive(b: ContentBlock): void {
    const { ctx } = this;
    switch (b.directiveName) {
      case 'space':
        this.enter('other');
        ctx.pager.blank();
        return;
      case 'pagebreak':
      case 'columnbreak':
      case 'numbering':
      case 'terms':
      case 'bank':
        return;
      default:
        ctx.warn('skipped', `The \`:::${b.directiveName ?? '?'}\` block is left out of the braille edition`);
    }
  }

  /** The chapter's notes, after its text, in the order they are cited. */
  notes(): void {
    const { ctx } = this;
    const { notes, defs } = ctx.chapter;
    if (notes.size === 0) return;
    this.enter('other');
    ctx.pager.blank();
    ctx.pager.push(cell('36').repeat(6));
    // A note cited only from another note joins the list as it is read.
    const done = new Set<string>();
    for (let more = true; more; ) {
      more = false;
      for (const [id, n] of [...notes]) {
        if (done.has(id)) continue;
        done.add(id);
        more = true;
        const def = defs.get(id);
        if (!def) continue;
        ctx.pager.block(spansCells(ctx, def.spans, `(${n}) `), 1, 3);
        this.placed(def);
      }
    }
  }
}
