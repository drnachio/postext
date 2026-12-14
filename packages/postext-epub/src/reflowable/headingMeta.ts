// Helpers for heading metadata carried in advancedDesign / openerBand slots
// (#2099, #2101) and paragraph-style group tracking (#2100, #2101).
import type { ResolvedConfig, VDTBlock } from 'postext';
import { dimensionToPx, featureFamilyParts, parseFontString, primaryFontFamily } from 'postext';
import type { CalloutNode, InlineItem, Node, ParagraphNode } from './model.js';
import { fontPx } from './inline.js';

export interface LastParaEntry {
  node: ParagraphNode;
  style?: string;
  contentIndex?: number;
  pageIndex: number;
  bottom: number;
}

/** Non-artifact `{attr.*}` text from a heading's `designOverlay` or page-spanning
 *  `openerBand` as a metadata paragraph, or undefined when none differs from `label`. */
export function headingDesignMeta(
  design: NonNullable<VDTBlock['designOverlay']>,
  attrs: Record<string, string> | undefined,
  label: string,
  dir: 'ltr' | 'rtl' | undefined,
): ParagraphNode | undefined {
  const seen = new Set<string>([label.trim()]);
  const inl: InlineItem[] = [];
  for (const b of design.blocks) {
    if (b.kind !== 'text' || b.artifact || !b.attr) continue;
    const raw = (attrs?.[b.attr] ?? b.lines.map((l) => l.text).join(' ')).trim();
    const text = raw.split(/(?:\\n|\r?\n)+/).map((s) => s.trim()).filter(Boolean).join(', ');
    if (!text || seen.has(text)) continue;
    seen.add(text);
    if (inl.length > 0) inl.push({ t: 'text', text: ' · ', fmt: {} });
    const italic = /\bitalic\b/i.test(b.fontString);
    inl.push({ t: 'text', text, fmt: italic ? { italic: true } : {} });
  }
  return inl.length > 0 ? { k: 'p', inl, cls: ['pt-heading-meta'], ...(dir ? { dir } : {}) } : undefined;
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

/** Apply `pt-space-<tier>` (from `:::space`) and `pt-break-before` (from `:::pagebreak`)
 *  classes to a block's class list, recording used tiers on the book (#2109). */
export function applyDirectiveClasses(
  block: VDTBlock,
  cls: string[],
  book: { spaceTiers?: Set<number>; pageBreaks?: boolean },
): void {
  if (block.pageBreakBefore) {
    cls.push('pt-break-before');
    book.pageBreaks = true;
  }
  if (block.spaceBefore && block.spaceBefore > 0) {
    const tier = Math.max(1, Math.min(3, Math.round(block.spaceBefore)));
    cls.push(`pt-space-${tier}`);
    (book.spaceTiers ??= new Set()).add(tier);
  }
}
