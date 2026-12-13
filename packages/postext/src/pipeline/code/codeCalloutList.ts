/**
 * The explanation list of a code listing's callouts (#2010): each item's
 * marker is the callouts' glyph for its number (`show: 'markers'`), or the
 * lines it explains, "Line 3" / "Lines 4–7" (`show: 'lines'`), set in the
 * number column, which is as wide as the list's widest marker.
 */

import type { CodeCalloutItem } from '../../parse/index.js';
import type { ResolvedConfig } from '../../vdt.js';
import type { ListItemResolved } from '../text/lists.js';
import { markerTextWidth } from '../text/lists.js';
import { resolvedCodeStyle } from '../../defaults/text/codeStyle.js';
import { conumSegment } from './codeCalloutGlyph.js';
import { conumAnchorId } from '../../parse/codeCallouts/binding.js';
import { resolvedLocale } from '../config.js';

/** "Line __n__" and "Lines __n__" in the languages of the docs. */
const LINE_LABELS: Record<string, [string, string]> = {
  en: ['Line __n__', 'Lines __n__'],
  es: ['Línea __n__', 'Líneas __n__'],
  ca: ['Línia __n__', 'Línies __n__'],
  fr: ['Ligne __n__', 'Lignes __n__'],
  it: ['Riga __n__', 'Righe __n__'],
  de: ['Zeile __n__', 'Zeilen __n__'],
  pt: ['Linha __n__', 'Linhas __n__'],
  el: ['Γραμμή __n__', 'Γραμμές __n__'],
  ru: ['Строка __n__', 'Строки __n__'],
  zh: ['第 __n__ 行', '第 __n__ 行'],
  ja: ['__n__ 行目', '__n__ 行目'],
  ar: ['السطر __n__', 'الأسطر __n__'],
};

/** The lines an item explains as printed: "3", "4–7", "3, 9" (numbered
 *  from the listing's `start`). */
export function calloutLinesText(lines: readonly number[], start: number): string {
  const nums = [...new Set(lines)].sort((a, b) => a - b).map((k) => k + start);
  const parts: string[] = [];
  for (let i = 0; i < nums.length; ) {
    let j = i;
    while (j + 1 < nums.length && nums[j + 1] === nums[j]! + 1) j++;
    parts.push(j > i ? `${nums[i]}–${nums[j]}` : String(nums[i]));
    i = j + 1;
  }
  return parts.join(', ');
}

/** The "Line 3" label of an item in `locale` (a BCP 47 tag). */
export function calloutLineLabel(lines: readonly number[], start: number, locale: string | undefined): string {
  const lang = (locale ?? 'en').toLowerCase().split('-')[0]!;
  const [one, many] = LINE_LABELS[lang] ?? LINE_LABELS.en!;
  const text = calloutLinesText(lines, start);
  const single = new Set(lines).size <= 1;
  return (single ? one : many).replace('__n__', text);
}

/** `item`'s list style with the callout marker in place of its number. */
export function codeCalloutListItem(item: CodeCalloutItem, base: ListItemResolved, resolved: ResolvedConfig): ListItemResolved {
  const cs = resolvedCodeStyle(resolved);
  const co = cs.callouts;
  if (co.show === 'none') return base;
  const bullet = base.bullet;
  const dpi = resolved.page.dpi;
  const sizePx = bullet.textFontSizePx;
  if (co.show === 'lines') {
    const locale = resolvedLocale(resolved);
    const label = (lines: readonly number[]): string => (lines.length > 0 ? calloutLineLabel(lines, item.start, locale) : String(item.number));
    const widest = Math.max(...item.list.map((e) => markerTextWidth(label(e.lines), bullet.bulletFontString)));
    return {
      ...base,
      bullet: { ...bullet, bulletText: label(item.lines), bulletWidthPx: widest, separatorText: undefined, prefixText: undefined },
      bulletXOffsetInColumn: bullet.indentPx,
    };
  }
  const glyph = co.list.glyph;
  const family = co.fontFamily ?? cs.fontFamily;
  const ink = bullet.bulletColor;
  const seg = conumSegment(co, glyph, item.number, family, sizePx, dpi, ink, item.id ? `#${conumAnchorId(item.id, item.number)}` : undefined);
  const widest = Math.max(seg.width, ...item.list.map((e) => conumSegment(co, glyph, e.number, family, sizePx, dpi, ink).width));
  return {
    ...base,
    bullet: { ...bullet, chip: seg.chip!, onBaseline: true, bulletWidthPx: widest, separatorText: undefined, prefixText: undefined },
    bulletXOffsetInColumn: bullet.indentPx,
  };
}
