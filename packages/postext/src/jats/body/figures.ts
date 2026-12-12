// Resources as JATS displays (#1964): pictures as `fig` with their
// `graphic`, tables as `table-wrap` holding an XHTML table, each with the
// label the engine numbers ("Figure 2"), its caption, its alternative text
// and its note (`attrib` under a figure, `table-wrap-foot` under a table).

import { parseInlineSnippetSpans } from '../../parse/inlineSnippet.js';
import { tableHeaderRowCount } from '../../pipeline/resources/resourceLayout/tableSlices.js';
import type { Resource, TableCell } from '../../types.js';
import { resourceXmlId, type JatsContext } from '../context.js';
import { el, esc } from '../xml.js';
import { inlineXml } from './inline.js';

/** A caption, note or cell's Markdown as inline markup, its forced line
 *  breaks as `sep`. */
function snippet(ctx: JatsContext, text: string, sep = ' '): string {
  const lines = text.replace(/\\\\/g, '\n').split(/\\\n|\n/);
  return lines.map((line) => inlineXml(ctx, { spans: parseInlineSnippetSpans(line.trim(), { citations: true, quotes: ctx.resolved.typography?.quotes }) })).filter(Boolean).join(sep);
}

/** "Figure 2", as the engine numbers the resource; undefined when it has
 *  no number. */
function labelOf(ctx: JatsContext, r: Resource): string | undefined {
  const entry = ctx.numbers.resources[r.id];
  const type = ctx.numbers.resourceTypes.find((t) => t.id === r.typeId);
  if (!entry?.number || !type?.captionPrefix) return undefined;
  return `${type.captionPrefix.trim()} ${entry.number}`;
}

function captionXml(ctx: JatsContext, r: Resource): string {
  return r.caption ? el('caption', undefined, el('p', undefined, snippet(ctx, r.caption))) : '';
}

const altText = (r: Resource): string => (r.altText?.trim() ? el('alt-text', undefined, esc(r.altText.trim())) : '');

function figXml(ctx: JatsContext, r: Resource, id: string): string {
  const authoring = ctx.settings.tagSet === 'authoring';
  const label = authoring ? undefined : labelOf(ctx, r);
  let display = '';
  const file = ctx.files.get(r.id);
  if (file) {
    const [mime, sub] = file.mediaType.split('/');
    display = el('graphic', { 'xlink:href': file.path, mimetype: mime, 'mime-subtype': sub }, altText(r));
  } else if (r.kind === 'video' && r.video?.url) {
    display = el('media', { 'xlink:href': r.video.url, mimetype: 'video' }, altText(r));
  } else if (r.kind === 'diagram' && r.diagram) {
    display = el('preformat', { 'preformat-type': r.diagram.format }, esc(r.diagram.source));
  } else if (r.kind === 'score' && r.score) {
    display = el('preformat', { 'preformat-type': r.score.format }, esc(r.score.source));
  }
  if (!file && (r.kind === 'bitmap' || r.kind === 'svg')) ctx.warn('figureMissing', `The figure "${r.id}" has no file to name`, r.id);
  // The alt text goes in the graphic when there is one (JATS4R), else on
  // the figure.
  const access = file || display.startsWith('<media') ? '' : altText(r);
  const attrib = r.note && !authoring ? el('attrib', undefined, snippet(ctx, r.note, '; ')) : '';
  return el('fig', { id, 'fig-type': r.kind === 'video' ? 'video' : undefined },
    (label ? el('label', undefined, esc(label)) : '') + captionXml(ctx, r) + access + display + attrib);
}

const ALIGN: Record<string, string> = { left: 'left', start: 'left', center: 'center', right: 'right', end: 'right', justify: 'justify' };
const VALIGN: Record<string, string> = { top: 'top', middle: 'middle', bottom: 'bottom' };

function cellXml(ctx: JatsContext, cell: TableCell, header: boolean): string {
  const name = header ? 'th' : 'td';
  return el(name, {
    colspan: cell.colSpan && cell.colSpan > 1 ? cell.colSpan : undefined,
    rowspan: cell.rowSpan && cell.rowSpan > 1 ? cell.rowSpan : undefined,
    align: cell.align ? ALIGN[cell.align] : undefined,
    valign: cell.verticalAlign ? VALIGN[cell.verticalAlign] : undefined,
  }, snippet(ctx, cell.content, '<break/>'));
}

function tableXml(ctx: JatsContext, r: Resource, id: string): string {
  const model = r.table!.model;
  const heads = tableHeaderRowCount(model);
  const rows = model.rows.map((row, i) => el('tr', undefined, row.filter((c) => !c.hiddenBy).map((c) => cellXml(ctx, c, c.isHeader ?? i < heads)).join('')));
  const cols = Math.max(1, ...model.rows.map((row) => row.reduce((n, c) => n + (c.hiddenBy ? 0 : c.colSpan ?? 1), 0)));
  const weights = model.columnWidths?.length === cols && model.columnWidths.every((w) => w > 0) ? model.columnWidths : undefined;
  const total = weights?.reduce((a, b) => a + b, 0) ?? 1;
  const colgroup = weights ? el('colgroup', undefined, weights.map((w) => el('col', { width: `${Math.round((w / total) * 1000) / 10}%` })).join('')) : '';
  const table = el('table', { frame: 'hsides', rules: 'groups' },
    colgroup + (heads ? el('thead', undefined, rows.slice(0, heads).join('')) : '') + el('tbody', undefined, rows.slice(heads).join('') || el('tr', undefined, el('td'))));
  const authoring = ctx.settings.tagSet === 'authoring';
  const label = authoring ? undefined : labelOf(ctx, r);
  const foot = r.note ? el('table-wrap-foot', undefined, el('p', undefined, snippet(ctx, r.note, '<break/>'))) : '';
  return el('table-wrap', { id }, (label ? el('label', undefined, esc(label)) : '') + captionXml(ctx, r) + altText(r) + table + foot);
}

/** A resource as a display element, once: '' when it was written already
 *  or cannot be. */
export function resourceXml(ctx: JatsContext, resourceId: string): string {
  const r = ctx.resources.get(resourceId);
  if (!r || ctx.placed.has(r.id)) return '';
  const id = resourceXmlId(ctx, r.id);
  ctx.placed.set(r.id, id);
  if (r.kind === 'table' && r.table) return tableXml(ctx, r, id);
  if (r.kind === 'bitmap' || r.kind === 'svg' || r.kind === 'video' || r.kind === 'diagram' || r.kind === 'score') {
    if (r.kind === 'diagram' || r.kind === 'score') ctx.warn('resourceUnsupported', `The ${r.kind} "${r.id}" is written as its source text: export it as a picture for a graphic`, r.id);
    return figXml(ctx, r, id);
  }
  ctx.warn('resourceUnsupported', `The resource "${r.id}" (${r.kind}) has no JATS form and is left out`, r.id);
  return '';
}
