// A block's text as JATS inline markup (#1964): the spans the engine
// parser reads, their emphasis as `bold`, `italic`, `sup`/`sub`, `sc`,
// `underline`, `strike` and `monospace`, links as `ext-link`, formulas as
// `inline-formula`, and notes, citations and cross-references as `xref`.

import type { InlineSpan } from '../../parse/types.js';
import type { JatsContext } from '../context.js';
import { el, esc } from '../xml.js';
import { inlineFormula } from './math.js';
import { citationAsRef, refXml } from './refs.js';

/** What the inline writer reads: a block's text, or a snippet's (a
 *  caption, a cell) with no source map. */
export interface InlineInput {
  spans: readonly InlineSpan[];
  /** The source offset of each character of the joined span text. */
  sourceMap?: readonly number[];
  /** Source ranges of the inline code. */
  inlineCode?: readonly { start: number; end: number }[];
}

interface Look {
  href?: string;
  underline: boolean;
  strike: boolean;
  code: boolean;
}

const sameLook = (a: Look, b: Look): boolean => a.href === b.href && a.underline === b.underline && a.strike === b.strike && a.code === b.code;

/** Characters the parser keeps in a block's text that JATS writes as
 *  something else, or not at all: a forced break (a space in running
 *  text), a tab, the object placeholders. */
function cleanText(text: string): string {
  return text.replace(/[\u2028\t]/g, ' ').replace(/[\uFFFC\u200B]/g, '');
}

/** A piece of text in the marks of its span and its look. */
function marked(text: string, span: InlineSpan, look: Look): string {
  let x = esc(cleanText(text));
  if (!x) return '';
  if (look.code) x = el('monospace', undefined, x);
  if (span.smallCaps) x = el('sc', undefined, x);
  if (look.strike) x = el('strike', undefined, x);
  if (look.underline) x = el('underline', undefined, x);
  if (span.script) x = el(span.script, undefined, x);
  if (span.italic) x = el('italic', undefined, x);
  if (span.bold) x = el('bold', undefined, x);
  return x;
}

/** A link: an `ext-link`, or an `xref` to an anchor of the article. */
function linkXml(ctx: JatsContext, href: string, inner: string): string {
  if (href.startsWith('#')) {
    const id = href.slice(1);
    const rid = ctx.anchors.get(id) ?? ctx.headings.get(id)?.xmlId;
    return rid ? el('xref', { rid }, inner) : inner;
  }
  return el('ext-link', { 'ext-link-type': 'uri', 'xlink:href': href }, inner);
}

/** The text of `input` as inline markup. */
export function inlineXml(ctx: JatsContext, input: InlineInput): string {
  const pieces: { href?: string; xml: string }[] = [];
  const push = (xml: string, href?: string) => {
    if (!xml) return;
    const last = pieces[pieces.length - 1];
    if (last && last.href === href) last.xml += xml;
    else pieces.push({ xml, ...(href !== undefined ? { href } : {}) });
  };
  const codeAt = (pos: number): boolean => {
    if (!input.inlineCode?.length || !input.sourceMap) return false;
    const src = input.sourceMap[pos];
    return src !== undefined && input.inlineCode.some((r) => src >= r.start && src < r.end);
  };
  let pos = 0;
  for (const span of input.spans) {
    const len = span.text.length;
    const at = pos;
    pos += len;
    if (span.math) { push(inlineFormula(ctx, span.math.tex)); continue; }
    if (span.footnote) { push(noteRef(ctx, span.footnote.id)); continue; }
    if (span.citation) {
      const ref = citationAsRef(ctx, span);
      push(ref ? refXml(ctx, ref) : ctx.citations?.xref(span) ?? esc(span.citation.raw));
      continue;
    }
    if (span.ref) { push(refXml(ctx, span.ref)); continue; }
    if (span.chip) { push(inlineXml(ctx, { spans: span.chip.spans.map((s) => ({ ...s, bold: s.bold || span.bold, italic: s.italic || span.italic })) })); continue; }
    if (span.swatch) { push(esc(span.swatch.icon?.alt ?? '')); continue; }
    if (span.inserted || span.labelTab) continue;
    // The span cut where its look changes: a link, a line, inline code.
    const lookAt = (k: number): Look => {
      const l: Look = { underline: false, strike: false, code: codeAt(at + k) };
      for (const link of span.links ?? []) {
        if (k < link.start || k >= link.end) continue;
        if (link.underline) l.underline = true;
        else if (link.strike) l.strike = true;
        else if (!link.mark && link.href) l.href = link.href;
      }
      return l;
    };
    if (len === 0) continue;
    let start = 0;
    let look = lookAt(0);
    for (let k = 1; k <= len; k++) {
      const next = k < len ? lookAt(k) : undefined;
      if (next && sameLook(look, next)) continue;
      push(marked(span.text.slice(start, k), span, look), look.href);
      if (!next) break;
      start = k;
      look = next;
    }
  }
  return pieces.map((p) => (p.href !== undefined ? linkXml(ctx, p.href, p.xml) : p.xml)).join('');
}

/** An `xref` to a footnote, numbered in the order notes are first cited. */
function noteRef(ctx: JatsContext, id: string): string {
  const def = ctx.noteDefs[ctx.chapter]?.get(id);
  if (!def) return esc(`[^${id}]`);
  let note = ctx.notes.find((n) => n.chapter === ctx.chapter && n.block === def);
  if (!note) {
    note = { xmlId: ctx.ids.fresh(`fn${ctx.notes.length + 1}`), label: String(ctx.notes.length + 1 - (ctx.noteBase ?? 0)), block: def, chapter: ctx.chapter };
    // Registered before its text is written: a note citing itself, or
    // another note, finds it.
    ctx.notes.push(note);
    note.xml = inlineXml(ctx, def);
    // The Authoring tag set keeps a note where it is cited.
    if (ctx.settings.tagSet === 'authoring') return el('fn', { id: note.xmlId }, el('p', undefined, note.xml));
  }
  return el('xref', { 'ref-type': 'fn', rid: note.xmlId }, el('sup', undefined, esc(note.label)));
}
