// The article's blocks as JATS (#1964): headings opening nested `sec`s,
// paragraphs, lists, quotations, code, verse, formulas, boxes and the
// figures and tables the text shows, each resource set where its
// `::resource` line stands or, cited only by `:ref`, after the block that
// first cites it. The article's parts (`:::abstract`, `:::acknowledgments`
// …) are handed to the collector that moves them to the front and back.

import type { ContentBlock } from '../../parse/types.js';
import type { Node } from '../../word/semantic/blocks.js';
import type { JatsContext } from '../context.js';
import { el, esc } from '../xml.js';
import { resourceXml } from './figures.js';
import { inlineXml, type InlineInput } from './inline.js';
import { displayFormula } from './math.js';
import { citationAsRef, resourceOf } from './refs.js';

/** Where the article's parts go: the collector, or nowhere inside one. */
export type PartSink = (name: string, node: Extract<Node, { container: ContentBlock }>) => void;

export interface FlowOptions {
  /** Only paragraphs and sections (an abstract, acknowledgments): lists
   *  and quotations become paragraphs, displays are left out. */
  justPara?: boolean;
  /** No `sec`: headings become bold paragraphs (a note, a box). */
  noSections?: boolean;
  parts?: PartSink;
  /** Heading blocks not written (the article's title). */
  skip?: ReadonlySet<ContentBlock>;
}

const ARTICLE_PARTS = new Set(['abstract', 'acknowledgments', 'acknowledgements', 'data-availability', 'conflict', 'supplementary']);

/** A block's text as inline markup. */
export const blockInline = (ctx: JatsContext, b: ContentBlock): string =>
  inlineXml(ctx, { spans: b.spans, sourceMap: b.sourceMap, ...(b.inlineCode ? { inlineCode: b.inlineCode } : {}) });

/** The `target` an index mark of the block points to (BITS, #2005). */
export function indexTarget(ctx: JatsContext, b: ContentBlock): string {
  const id = ctx.indexTargets?.get(b);
  return id ? el('target', { id }) : '';
}

/** The block's text cut into lines at `\n` (a stanza's lines). */
function lines(b: ContentBlock): InlineInput[] {
  const out: InlineInput[] = [];
  let spans: ContentBlock['spans'] = [];
  let map: number[] = [];
  let pos = 0;
  for (const s of b.spans) {
    const parts = s.text.split('\n');
    parts.forEach((t, i) => {
      if (i > 0) {
        out.push({ spans, sourceMap: map });
        spans = [];
        map = [];
        pos++;
      }
      if (t || (s.math || s.footnote || s.citation || s.ref)) spans = [...spans, { ...s, text: t }];
      map = [...map, ...b.sourceMap.slice(pos, pos + t.length)];
      pos += t.length;
    });
  }
  out.push({ spans, sourceMap: map });
  return out;
}

/** The resources a block cites by `:ref` or by a citation that names one. */
function citedResources(ctx: JatsContext, b: ContentBlock): string[] {
  const out: string[] = [];
  for (const s of b.spans) {
    const ref = s.ref ?? (s.citation ? citationAsRef(ctx, s) : undefined);
    const r = ref ? resourceOf(ctx, ref.resourceId) : undefined;
    if (r) out.push(r.id);
  }
  return out;
}

interface Sec { level: number; head: string; body: string[] }

export class Flow {
  private readonly root: string[] = [];
  private readonly open: Sec[] = [];

  constructor(private readonly ctx: JatsContext, private readonly o: FlowOptions = {}) {}

  private add(xml: string): void {
    if (!xml) return;
    (this.open.length ? this.open[this.open.length - 1]!.body : this.root).push(xml);
  }

  private close(level: number): void {
    while (this.open.length && this.open[this.open.length - 1]!.level >= level) {
      const s = this.open.pop()!;
      // A heading with nothing under it (a "References" heading over a
      // `:::bibliography`, whose list goes to <back>) writes no section.
      if (!s.body.length) continue;
      this.add(`${s.head}${s.body.join('')}</sec>`);
    }
  }

  /** Add markup where the flow stands (in the innermost open section). */
  append(xml: string): void {
    this.add(xml);
  }

  /** Add sections after every open one is closed. */
  appendSections(xml: string): void {
    this.close(0);
    this.add(xml);
  }

  /** The written flow. */
  finish(): string {
    this.close(0);
    return this.root.join('');
  }

  /** Text that floats after `b`: the resources it is the first to cite. */
  private follow(b: ContentBlock): void {
    if (this.o.justPara) return;
    for (const id of citedResources(this.ctx, b)) {
      if (!this.ctx.blockResources.has(id)) this.add(resourceXml(this.ctx, id));
    }
  }

  private heading(b: ContentBlock): void {
    const ctx = this.ctx;
    const title = blockInline(ctx, b);
    if (this.o.noSections) {
      this.add(el('p', undefined, el('bold', undefined, title)));
      return;
    }
    const level = b.level ?? 1;
    this.close(level);
    const target = ctx.sections.get(b);
    const xmlId = target?.xmlId ?? ctx.ids.fresh('sec');
    const number = target?.number;
    const label = number && ctx.settings.tagSet !== 'authoring' ? el('label', undefined, esc(number)) : '';
    const secType = b.attrs?.['sec-type'];
    this.open.push({ level, head: `<sec${secType ? ` sec-type="${esc(secType)}"` : ''} id="${xmlId}">${label}${el('title', undefined, title)}`, body: [] });
    this.follow(b);
  }

  /** Write the nodes in order. */
  nodes(nodes: readonly Node[]): this {
    for (let i = 0; i < nodes.length; i++) {
      const n = nodes[i]!;
      if ('container' in n) { this.container(n); continue; }
      const b = n.block;
      if (b.type === 'listItem') {
        const items: ContentBlock[] = [];
        while (i < nodes.length && !('container' in nodes[i]!) && (nodes[i] as { block: ContentBlock }).block.type === 'listItem') items.push((nodes[i++] as { block: ContentBlock }).block);
        i--;
        this.add(this.o.justPara ? items.map((it) => el('p', undefined, indexTarget(this.ctx, it) + blockInline(this.ctx, it))).join('') : listXml(this.ctx, items));
        for (const it of items) this.follow(it);
        continue;
      }
      if (b.type === 'blockquote') {
        const quote: ContentBlock[] = [];
        while (i < nodes.length && !('container' in nodes[i]!) && (nodes[i] as { block: ContentBlock }).block.type === 'blockquote') quote.push((nodes[i++] as { block: ContentBlock }).block);
        i--;
        const ps = quote.map((q) => el('p', undefined, indexTarget(this.ctx, q) + blockInline(this.ctx, q))).join('');
        this.add(this.o.justPara ? ps : el('disp-quote', undefined, ps));
        for (const q of quote) this.follow(q);
        continue;
      }
      this.block(b);
    }
    return this;
  }

  private container(n: Extract<Node, { container: ContentBlock }>): void {
    const c = n.container;
    const name = c.containerName ?? '';
    if (ARTICLE_PARTS.has(name)) {
      if (this.o.parts) this.o.parts(name, n);
      else this.nodes(n.children);
      return;
    }
    if (name === 'solution' || name === 'hint') return;
    if (name === 'callout' && !this.o.justPara) {
      const attrs = c.containerAttrs ?? {};
      const inner = new Flow(this.ctx, { noSections: true, ...(this.o.skip ? { skip: this.o.skip } : {}) }).nodes(n.children).finish();
      const caption = attrs.title ? el('caption', undefined, el('title', undefined, esc(attrs.title))) : '';
      const id = attrs.id ? this.ctx.ids.fresh(attrs.id) : undefined;
      this.add(el('boxed-text', { id, 'content-type': attrs.type }, caption + (inner || el('p'))));
      return;
    }
    this.nodes(n.children);
  }

  private block(b: ContentBlock): void {
    const ctx = this.ctx;
    if (this.o.skip?.has(b)) return;
    switch (b.type) {
      case 'heading':
        this.heading(b);
        return;
      case 'paragraph': {
        if (b.footnoteDef !== undefined) return;
        if (b.verse && !this.o.justPara) {
          this.add(el('verse-group', undefined, lines(b).map((l) => el('verse-line', undefined, inlineXml(ctx, l))).join('')));
        } else {
          const anchors = (b.anchorMarks ?? []).map((m) => ctx.anchors.get(m.anchorId)).filter((x): x is string => !!x).map((id) => el('target', { id })).join('');
          const text = anchors + indexTarget(ctx, b) + blockInline(ctx, b);
          if (text.trim()) this.add(el('p', undefined, text));
        }
        this.follow(b);
        return;
      }
      case 'mathDisplay':
        if (b.tex === undefined) return;
        this.add(this.o.justPara ? el('p', undefined, displayFormula(ctx, b.tex)) : displayFormula(ctx, b.tex));
        return;
      case 'code': {
        if (this.o.justPara) return;
        const text = b.code?.lines.join('\n') ?? b.text;
        this.add(b.code?.lang ? el('code', { language: b.code.lang, 'xml:space': 'preserve' }, esc(text)) : el('preformat', { 'xml:space': 'preserve' }, esc(text)));
        return;
      }
      case 'resourceBlock':
        if (b.resourceId && !this.o.justPara) this.add(resourceXml(ctx, b.resourceId));
        return;
      case 'score':
        ctx.warn('blockUnsupported', 'A music score in the text is left out of the JATS file');
        return;
      case 'directive':
        if (b.directiveName === 'page' || b.directiveName === 'strip') ctx.warn('blockUnsupported', `A comic ${b.directiveName} is left out of the JATS file`);
        return;
      default:
        return;
    }
  }
}

/** Consecutive list items as nested `list`s. */
export function listXml(ctx: JatsContext, items: readonly ContentBlock[]): string {
  const depth = (b: ContentBlock) => Math.max(1, b.depth ?? 1);
  const top = Math.min(...items.map(depth));
  let i = 0;
  const level = (d: number): string => {
    let out = '';
    while (i < items.length && depth(items[i]!) >= d) {
      const kind = items[i]!.listKind ?? 'unordered';
      const start = items[i]!.startNumber;
      let inner = '';
      let k = 0;
      while (i < items.length && depth(items[i]!) === d && (items[i]!.listKind ?? 'unordered') === kind) {
        const b = items[i++]!;
        const label = kind === 'ordered' && start !== undefined && start !== 1 ? el('label', undefined, `${start + k}.`) : '';
        let nested = '';
        while (i < items.length && depth(items[i]!) > d) nested += level(depth(items[i]!));
        inner += el('list-item', undefined, label + el('p', undefined, indexTarget(ctx, b) + blockInline(ctx, b)) + nested);
        k++;
      }
      if (!inner) break;
      out += el('list', { 'list-type': kind === 'ordered' ? 'order' : 'bullet' }, inner);
    }
    return out;
  };
  return level(top);
}
