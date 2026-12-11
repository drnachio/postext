// The rows of a list of resources (`:::toc{of="figure"}`, #1949): a list
// of figures, of tables, of any resource type, set as a contents is.

import type { ContentBlock, InlineSpan, TocBlockInfo } from '../../parse/index.js';
import { parseTocGroupHead } from '../../defaults/structure/toc.js';
import type { OutlineEntry, ResolvedTocListConfig } from '../../types.js';
import type { ResolvedConfig } from '../../vdt.js';
import { firstSentenceRuns } from './resourceList.js';
import { groupTocRows, type TocRow } from './tocGroups.js';

/** The list style a row of a list of resources of type `typeId` is set
 *  in (`toc.lists.<type>`, else the default list style), with the
 *  directive's `label` and `caption` over it. */
export function tocListStyle(resolved: ResolvedConfig, typeId: string, attrs?: Readonly<Record<string, string>>): ResolvedTocListConfig {
  const style = resolved.toc.lists[typeId] ?? resolved.toc.list;
  const label = attrs?.label?.trim();
  const caption = attrs?.caption?.trim();
  if (label !== 'number' && label !== 'prefixed' && caption !== 'full' && caption !== 'sentence') return style;
  return {
    ...style,
    ...(label === 'number' || label === 'prefixed' ? { label } : {}),
    ...(caption === 'full' || caption === 'sentence' ? { caption } : {}),
  };
}

/** What a list row of `entry` prints: its number column and its caption
 *  runs (the short caption, else the caption or its first sentence). */
export function resourceRowText(entry: OutlineEntry, style: Pick<ResolvedTocListConfig, 'label' | 'caption'>): { number: string; spans: InlineSpan[]; text: string } {
  const r = entry.resource!;
  const prefix = r.prefix.trim();
  const number = style.label === 'prefixed'
    ? (entry.number ? (prefix ? `${prefix}\u00a0${entry.number}` : entry.number) : prefix)
    : entry.number;
  const runs = r.short ? r.short.spans : style.caption === 'sentence' ? firstSentenceRuns(entry.spans ?? []) : (entry.spans ?? []);
  // A resource with no caption still has its row: a no-break space holds
  // the line the leader and the page number are set on.
  const spans: InlineSpan[] = runs.length > 0 ? runs.map((s) => ({ text: s.text, bold: s.bold, italic: s.italic })) : [{ text: '\u00a0', bold: false, italic: false }];
  return { number, spans, text: spans.map((s) => s.text).join('') };
}

/**
 * The rows of a list of resources (`:::toc{of="figure,table"}`, #1949):
 * one per resource of the types listed, in book order, its number in the
 * number column, its caption, a leader and the page it landed on. With
 * `keep="1"` (a heading level) the resources go under the title of the
 * heading they stand under, each block kept on one column as a contents
 * keeps its blocks; headings with no resource listed under them print no
 * row.
 */
export function resourceListBlocks(
  directive: ContentBlock,
  types: readonly string[],
  outline: readonly OutlineEntry[],
  resolved: ResolvedConfig,
  groupIds: { next: number },
): ContentBlock[] {
  const attrs = directive.directiveAttrs;
  const wanted = new Set(types);
  const base = { sourceStart: directive.sourceStart, sourceEnd: directive.sourceEnd };
  const keepAttr = attrs?.keep?.trim().toLowerCase();
  const head = keepAttr ? parseTocGroupHead(keepAttr) : undefined;
  const headLevel = typeof head === 'number' ? head : undefined;
  const rows: TocRow[] = [];
  // Each list's numbers, for its number column (one array per type).
  const numbers = new Map<string, string[]>();
  const listed: { entry: OutlineEntry; number: string; spans: InlineSpan[]; text: string }[] = [];
  for (const entry of outline) {
    if (entry.kind !== 'resource' || !entry.resource || !wanted.has(entry.resource.typeId)) continue;
    const row = resourceRowText(entry, tocListStyle(resolved, entry.resource.typeId, attrs));
    listed.push({ entry, ...row });
    if (row.number) {
      const list = numbers.get(entry.resource.typeId);
      if (list) list.push(row.number);
      else numbers.set(entry.resource.typeId, [row.number]);
    }
  }
  if (listed.length === 0) return [];
  // Heading rows: the numbers of the level's numbered headings, for theirs.
  const headNumbers: string[] = [];
  if (headLevel !== undefined) {
    for (const e of outline) if (e.kind === 'heading' && e.level === headLevel && e.numbered && e.number) headNumbers.push(e.number);
  }
  let pendingHead: OutlineEntry | undefined;
  let k = 0;
  for (const entry of outline) {
    if (headLevel !== undefined && entry.kind === 'heading' && entry.level <= headLevel) {
      pendingHead = entry.level === headLevel ? entry : undefined;
      continue;
    }
    if (entry.kind !== 'resource' || listed[k]?.entry !== entry) continue;
    const row = listed[k++]!;
    const typeId = entry.resource!.typeId;
    if (pendingHead) {
      const h = pendingHead;
      pendingHead = undefined;
      const spans: InlineSpan[] = h.spans && h.spans.length > 0 ? h.spans.map((s) => ({ text: s.text, bold: s.bold, italic: s.italic })) : [{ text: h.title, bold: false, italic: false }];
      const info: TocBlockInfo = {
        kind: 'entry', level: h.level, number: h.number, numbered: h.numbered, list: typeId,
        ...(h.pageIndex !== undefined ? { pageIndex: h.pageIndex } : {}),
        ...(h.numbered && h.number ? { levelNumbers: headNumbers } : {}),
        ...(h.headingSource !== undefined ? { headingSource: h.headingSource } : {}),
      };
      rows.push({ block: { ...base, type: 'paragraph', text: h.title, spans, sourceMap: new Array<number>(h.title.length).fill(directive.sourceStart), toc: { ...info, listHead: true } }, rank: h.level });
    }
    const info: TocBlockInfo = {
      kind: 'entry', level: 7, number: row.number, numbered: row.number.length > 0, list: typeId, resourceId: entry.resource!.id,
      ...(entry.pageLabel !== undefined ? { pageLabel: entry.pageLabel } : {}),
      ...(entry.pageIndex !== undefined ? { pageIndex: entry.pageIndex } : {}),
      ...(row.number ? { levelNumbers: numbers.get(typeId) } : {}),
    };
    rows.push({ block: { ...base, type: 'paragraph', text: row.text, spans: row.spans, sourceMap: new Array<number>(row.text.length).fill(directive.sourceStart), toc: info }, rank: 7 });
  }
  return headLevel === undefined ? rows.map((r) => r.block) : groupTocRows(rows, headLevel, resolved, groupIds);
}
