// Helpers for heading metadata carried in advancedDesign / openerBand slots
// (#2099, #2101, #2112) and paragraph-style group tracking (#2100, #2101).
import type { ResolvedConfig, ResolvedDesignElement, VDTBlock, VDTDesignTextBlock } from 'postext';
import { dimensionToPx, featureFamilyParts, parseFontString, primaryFontFamily } from 'postext';
import type { CalloutNode, Format, InlineItem, Node, ParagraphNode } from './model.js';
import { fontPx, idOf, tcyRuns } from './inline.js';

export interface LastParaEntry {
  node: ParagraphNode;
  style?: string;
  contentIndex?: number;
  pageIndex: number;
  bottom: number;
}

const ATTR_REF_RE = /\{attr\.([A-Za-z_][A-Za-z0-9_-]*)\}/g;
const LEADING_SEP_RE = /^\s*[·•|]\s*/;

function trimLeadingSep(items: InlineItem[]): InlineItem[] {
  const out = items.map((item) => ({ ...item }));
  for (let i = 0; i < out.length; i++) {
    const it = out[i]!;
    if (it.t !== 'text') break;
    const stripped = it.text.replace(LEADING_SEP_RE, '');
    if (stripped.length > 0) {
      it.text = stripped;
      return out.slice(i);
    }
  }
  return [];
}

function designBlockItems(b: VDTDesignTextBlock, italic: boolean): InlineItem[] {
  const out: InlineItem[] = [];
  const baseWeight = parseFontString(b.fontString)?.weight ?? 400;
  b.lines.forEach((line, li) => {
    if (li > 0 && out.length > 0) out.push({ t: 'text', text: ' ', fmt: {} });
    if (line.runs && line.runs.length > 0) {
      for (const run of line.runs) {
        if (run.leader || !run.text) continue;
        const parsed = parseFontString(run.fontString);
        const fmt: Format = {};
        if (parsed ? parsed.style === 'italic' : italic) fmt.italic = true;
        if ((parsed?.weight ?? baseWeight) >= 600) fmt.bold = true;
        if (run.baselineShift && run.baselineShift < 0) fmt.script = 'sup';
        else if (run.baselineShift && run.baselineShift > 0) fmt.script = 'sub';
        out.push({ t: 'text', text: run.text, fmt });
      }
    } else if (line.text) {
      out.push({ t: 'text', text: line.text, fmt: italic ? { italic: true } : {} });
    }
  });
  return out;
}

function hasStyledRuns(b: VDTDesignTextBlock, italic: boolean): boolean {
  const baseWeight = parseFontString(b.fontString)?.weight ?? 400;
  return b.lines.some((l) => l.runs?.some((r) => {
    if (r.leader || !r.text) return false;
    if (r.baselineShift) return true;
    const p = parseFontString(r.fontString);
    return (p ? p.style === 'italic' : italic) !== italic
      || ((p?.weight ?? baseWeight) >= 600) !== (baseWeight >= 600);
  }) ?? false);
}

function isCompositeAttrElement(
  el: ResolvedDesignElement | undefined,
  attrs: Record<string, string> | undefined,
): boolean {
  if (!el || el.kind !== 'text' || /\{titleText\}/.test(el.content) || !attrs) return false;
  let matched = false;
  for (const m of el.content.matchAll(ATTR_REF_RE)) {
    if (attrs[m[1]!]?.trim()) matched = true;
  }
  return matched;
}

function headingSlotElements(block: VDTBlock, config: ResolvedConfig): readonly ResolvedDesignElement[] | undefined {
  const style = block.headingStyleId ? config.headingStyles.find((s) => s.id === block.headingStyleId) : undefined;
  if (style?.overrides.advancedDesign?.enabled) return style.overrides.advancedDesign.slot.elements;
  const level = config.headings.levels.find((l) => l.level === (block.headingLevel ?? 1));
  return level?.advancedDesign?.enabled ? level.advancedDesign.slot.elements : undefined;
}

/** Non-artifact `{attr.*}` text from a heading's `designOverlay` or page-spanning
 *  `openerBand` as a metadata paragraph, or undefined when none differs from `label`. */
export function headingDesignMeta(
  design: NonNullable<VDTBlock['designOverlay']>,
  block: VDTBlock,
  config: ResolvedConfig,
  label: string,
): ParagraphNode | undefined {
  const attrs = block.attrs;
  const slotElements = headingSlotElements(block, config);
  const norm = (s: string) => s.replace(/\s+/g, ' ').trim().toLowerCase();
  const seen = new Set<string>([label.trim()]);
  const entries: { text: string; items: InlineItem[] }[] = [];
  for (const b of design.blocks) {
    if (b.kind !== 'text' || b.artifact) continue;
    const composite = !b.attr && isCompositeAttrElement(
      slotElements?.find((el) => el.id === b.elementId),
      attrs,
    );
    if (!b.attr && !composite) continue;
    const italic = /\bitalic\b/i.test(b.fontString);
    const cap = b.elementId
      ? design.blocks.find((d): d is VDTDesignTextBlock => d.kind === 'text' && d.elementId === `${b.elementId}-dropcap`)
      : undefined;
    const capText = cap ? cap.lines.map((l) => l.text).join('') : '';
    if (composite || hasStyledRuns(b, italic)) {
      const text = (capText + b.lines.map((l) => l.text).join(' ')).trim();
      if (!text || seen.has(text)) continue;
      seen.add(text);
      const items = designBlockItems(b, italic);
      if (capText && items.length > 0) {
        const first = items[0]!;
        if (first.t === 'text' && !first.fmt.bold && !first.fmt.script && Boolean(first.fmt.italic) === italic) {
          items[0] = { ...first, text: capText + first.text };
        } else {
          items.unshift({ t: 'text', text: capText, fmt: italic ? { italic: true } : {} });
        }
      }
      if (items.length > 0) entries.push({ text, items });
    } else {
      const raw = (attrs?.[b.attr!] ?? (capText + b.lines.map((l) => l.text).join(' '))).trim();
      const text = raw.split(/(?:\\n|\r?\n)+/).map((s) => s.trim()).filter(Boolean).join(', ');
      if (!text || seen.has(text)) continue;
      seen.add(text);
      entries.push({ text, items: [{ t: 'text', text, fmt: italic ? { italic: true } : {} }] });
    }
  }
  // Drop any contiguous run of `{attr.*}` display lines whose space-joined text
  // reproduces the heading's own title (e.g. a stacked playbill title, #2119).
  const target = norm(label);
  for (let i = 0; i < entries.length; i++) {
    let joined = '';
    for (let j = i; j < entries.length; j++) {
      joined = joined ? `${joined} ${norm(entries[j]!.text)}` : norm(entries[j]!.text);
      if (joined === target) { entries.splice(i, j - i + 1); i--; break; }
      if (!target.startsWith(joined)) break;
    }
  }
  const inl: InlineItem[] = [];
  for (const entry of entries) {
    const items = inl.length > 0 ? trimLeadingSep(entry.items) : entry.items;
    if (items.length === 0) continue;
    if (inl.length > 0) inl.push({ t: 'text', text: ' · ', fmt: {} });
    inl.push(...items);
  }
  const vertical = config.layout.writingMode === 'vertical-rl';
  const cjk = config.cjk;
  const tcy = vertical && cjk && (cjk.region === 'japan' || cjk.uprightDigits > 0)
    ? { region: cjk.region, uprightDigits: cjk.uprightDigits } : undefined;
  const out = tcy ? inl.flatMap((it): InlineItem[] => it.t === 'text' && !it.fmt.tcy && !it.fmt.orientation
    ? tcyRuns(it.text, tcy).map(([text, cell]) => ({ t: 'text', text, fmt: cell ? { ...it.fmt, tcy: true } : it.fmt }))
    : [it]) : inl;
  return out.length > 0 ? { k: 'p', inl: out, cls: ['pt-heading-meta'], ...(block.direction ? { dir: block.direction } : {}) } : undefined;
}

/** True when a hidden heading is the continuation half of a print spread whose
 *  title and full picture were just emitted by the preceding heading (#2117). */
export function isSpreadContinuation(
  design: VDTBlock['designOverlay'] | undefined,
  block: VDTBlock,
  book: { images: Set<string>; headings: readonly { label: string }[] },
): boolean {
  if (!block.hidden || !design) return false;
  const prev = book.headings[book.headings.length - 1]?.label;
  const title = (block.sourceTitle ?? block.lines.map((l) => l.text).join(' ')).trim();
  if (!prev || !title || prev !== title) return false;
  let repeatedImage = false;
  for (const b of design.blocks) {
    if (b.kind === 'text' && !b.artifact) return false;
    if (b.kind === 'image' && b.fileId && b.altText) {
      if (!book.images.has(b.fileId)) return false;
      repeatedImage = true;
    }
  }
  return repeatedImage;
}

/** Content nodes from a heading's `designOverlay` or page-spanning `openerBand`:
 *  its metadata paragraph plus any non-decorative content pictures (`altText`),
 *  deduplicated by `fileId` so spread halves emit the plate once (#2117). */
export function headingDesignNodes(
  design: NonNullable<VDTBlock['designOverlay']>,
  block: VDTBlock,
  config: ResolvedConfig,
  label: string,
  book: { images: Set<string>; altText: boolean },
): Node[] {
  const out: Node[] = [];
  const meta = headingDesignMeta(design, block, config, label);
  if (meta) out.push(meta);
  for (const b of design.blocks) {
    if (b.kind !== 'image' || !b.fileId || !b.altText || book.images.has(b.fileId)) continue;
    book.images.add(b.fileId);
    book.altText = true;
    out.push({
      k: 'figure',
      id: idOf('hd-', `${block.pageIndex}-${b.fileId}`),
      pre: [],
      fileId: b.fileId,
      alt: b.altText,
      caption: [],
      captionAbove: false,
      note: [],
    });
  }
  return out;
}

/** Innermost enclosing callout style id for a styled paragraph inside a callout,
 *  used to emit callout-scoped paragraph-style CSS overrides (#2101). */
export function enclosingCalloutStyle(
  block: VDTBlock,
  calloutIds: ReadonlySet<number>,
  callouts: ReadonlyMap<number, { node: CalloutNode }>,
): string | undefined {
  if (block.containerId === undefined || !calloutIds.has(block.containerId)) return undefined;
  const ids = [block.containerId, ...(block.calloutPath ?? [])];
  for (let i = ids.length - 1; i >= 0; i--) {
    const sid = callouts.get(ids[i]!)?.node.styleId;
    if (sid) return sid;
  }
  return undefined;
}

/** Mark the previous paragraph with `pt-ps-mid` when `block` continues the same
 *  `:::paragraphs` group (#2100). */
export function markPreviousInGroup(prev: LastParaEntry | undefined, nodes: Node[], paraStyle: string, block: VDTBlock): void {
  if (!prev || prev.style !== paraStyle || nodes[nodes.length - 1] !== prev.node) return;
  const sameGroup = block.contentIndex !== undefined && prev.contentIndex !== undefined
    ? block.contentIndex === prev.contentIndex + 1
    : prev.pageIndex === block.pageIndex && block.bbox.y - prev.bottom <= 1;
  if (sameGroup) (prev.node.cls ??= []).push('pt-ps-mid');
}

/** A drop cap's family as CSS names it: single-quoted, a feature family as its base family. */
export function capFamily(family: string): string {
  const parts = featureFamilyParts(family);
  return (parts.features.length > 0 || parts.axes.length > 0 || parts.instance ? `'${parts.family}'` : family).replace(/"/g, "'");
}

/** The paragraph style a block of a `:::paragraphs` container was set in, told by its type. */
export function paragraphStyleOf(block: VDTBlock, config: ResolvedConfig, bodyPx: number): string | undefined {
  const px = fontPx(block.fontString);
  const italic = /\bitalic\b/.test(block.fontString);
  const familyOf = (f: string) => primaryFontFamily(f).replace(/^['"]|['"]$/g, '');
  const blockFamily = parseFontString(block.fontString)?.family;
  const sameFamily = (f: string) => (blockFamily !== undefined ? blockFamily === familyOf(f) : block.fontString.includes(familyOf(f)));
  const body = config.bodyText;
  const asBody = Math.abs(px - bodyPx) < 0.01 && !italic && block.textAlign === body.textAlign && sameFamily(body.fontFamily);
  if (asBody) return undefined;
  const matches = config.paragraphStyles.filter((s) => {
    const size = dimensionToPx(s.fontSize, config.page.dpi, bodyPx);
    return Math.abs(size - px) < 0.01 && s.italic === italic && s.textAlign === block.textAlign && sameFamily(s.fontFamily);
  });
  return matches.length === 1 ? matches[0]!.id : undefined;
}

const BLOCK_ALIGN: Readonly<Record<string, string>> = { left: 'start', right: 'end', center: 'center', justify: 'justify' };

/** Apply `pt-space-<tier>` (from `:::space`), `pt-break-before` (from `:::pagebreak`)
 *  and inline `:::paragraphs` layout overrides (`align`, `indent`, `endIndent`, #2184).
 *  When `host` is given (a callout whose first child carries the directive), hoist
 *  onto the callout so a page break or space never splits title from body (#2180). */
export function applyDirectiveClasses(
  block: VDTBlock,
  cls: string[],
  book: { spaceTiers?: Set<number>; pageBreaks?: boolean },
  host?: { cls?: string[] },
  para?: { style?: string },
): void {
  const target = host ? (host.cls ??= []) : cls;
  if (block.pageBreakBefore) {
    if (!target.includes('pt-break-before')) target.push('pt-break-before');
    book.pageBreaks = true;
  }
  if (block.spaceBefore && block.spaceBefore > 0) {
    const tier = Math.max(1, Math.min(3, Math.round(block.spaceBefore)));
    const name = `pt-space-${tier}`;
    if (!target.includes(name)) target.push(name);
    (book.spaceTiers ??= new Set()).add(tier);
  }
  const pl = para ? block.paragraphLayout : undefined;
  if (pl && para) {
    const decls: string[] = [];
    const r = (n: number) => Math.round(n * 1000) / 1000;
    if (pl.textAlign) {
      decls.push(`text-align:${BLOCK_ALIGN[pl.textAlign] ?? 'start'}`);
      if (pl.textAlign === 'right' || pl.textAlign === 'center') decls.push('text-indent:0');
    }
    if (pl.indentEm !== undefined) decls.push(`margin-inline-start:${r(pl.indentEm)}em`);
    if (pl.endIndentEm !== undefined) decls.push(`margin-inline-end:${r(pl.endIndentEm)}em`);
    if (decls.length > 0) para.style = decls.join(';');
  }
}

/** Enclosing callout when `block` is its first child, so `:::pagebreak` / `:::space`
 *  before the callout hoists onto `<aside>` rather than splitting title and body (#2180). */
export function leadingCallout(
  block: VDTBlock,
  state: { nodes: readonly Node[] },
  calloutIds: ReadonlySet<number>,
  callouts: ReadonlyMap<number, { node: CalloutNode }>,
): CalloutNode | undefined {
  if (state.nodes.length > 0 || block.containerId === undefined || !calloutIds.has(block.containerId)) return undefined;
  const path = block.calloutPath;
  return callouts.get(path && path.length > 0 ? path[path.length - 1]! : block.containerId)?.node;
}
