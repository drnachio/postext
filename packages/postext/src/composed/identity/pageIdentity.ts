// Composed-page identity (#2287): printed label (`::::page{label="…"}`) and
// stable identifier (`::::page{id="…"}` / `::::page{#…}`), stamped onto
// `VDTPage` before running heads, continuation marks, TOC and exports, and
// validated for duplicate ids, duplicate labels and out-of-sequence labels.

import type { ContentWarning, VDTPage } from '../../vdt.js';
import { formatNumeral } from '../../numerals/numbering/counters.js';
import type { NumeralStyle } from '../../numerals/numbering/styles.js';

export interface ParsedPageLabel {
  kind: 'decimal' | 'lower-roman' | 'upper-roman';
  value: number;
}

const ROMAN_VAL: Record<string, number> = { i: 1, v: 5, x: 10, l: 50, c: 100, d: 500, m: 1000 };

function parseRoman(s: string): number | undefined {
  const low = s.toLowerCase();
  if (!/^[ivxlcdm]+$/.test(low)) return undefined;
  let total = 0;
  for (let i = 0; i < low.length; i++) {
    const v = ROMAN_VAL[low[i]!]!;
    const next = i + 1 < low.length ? ROMAN_VAL[low[i + 1]!]! : 0;
    total += v < next ? -v : v;
  }
  return total > 0 && total <= 3999 ? total : undefined;
}

/** Parse a printed label into a canonical sequential numeral if it is a
 *  plain positive decimal integer or canonical lower/upper Roman numeral. */
export function parsePageLabelOrder(label: string): ParsedPageLabel | undefined {
  if (/^[1-9]\d*$/.test(label)) {
    const value = Number(label);
    if (Number.isSafeInteger(value)) return { kind: 'decimal', value };
  }
  if (/^[ivxlcdm]+$/.test(label)) {
    const value = parseRoman(label);
    if (value !== undefined && formatNumeral(value, 'lower-roman') === label) {
      return { kind: 'lower-roman', value };
    }
  }
  if (/^[IVXLCDM]+$/.test(label)) {
    const value = parseRoman(label);
    if (value !== undefined && formatNumeral(value, 'upper-roman') === label) {
      return { kind: 'upper-roman', value };
    }
  }
  return undefined;
}

/** Return the next sequential label for the second page of a spread when
 *  the spread fence gave a single numeric or Roman `label`, or `''` for an
 *  explicitly unlabelled spread; `undefined` for arbitrary custom labels. */
function spreadSecondLabel(label: string): { label: string; parsed?: ParsedPageLabel } | undefined {
  if (label === '') return { label: '' };
  const parsed = parsePageLabelOrder(label);
  if (!parsed) return undefined;
  const nextVal = parsed.value + 1;
  return {
    label: formatNumeral(nextVal, parsed.kind),
    parsed: { kind: parsed.kind, value: nextVal },
  };
}

/** Stamp composed-page `id` and `label` onto `doc.pages` right after
 *  `buildPageLabels` (and before `fillPageMarks` / `buildHeadersAndFooters`). */
export function stampComposedPageIdentity(pages: readonly VDTPage[]): void {
  const seenSpreadFence = new Set<number>();
  for (const page of pages) {
    const c = page.composed;
    if (!c || c.continuationOf !== undefined) continue;
    const isSecondSpreadSide = c.spread !== undefined && seenSpreadFence.has(c.fenceIndex);
    if (c.spread !== undefined) seenSpreadFence.add(c.fenceIndex);
    // Stable page id: attached to the primary (opening) page of the fence.
    if (c.id && !isSecondSpreadSide) {
      page.id = c.id;
    }
    // Explicit printed label (`label="…"`).
    if (c.label !== undefined) {
      if (!isSecondSpreadSide) {
        page.pageLabel = c.label;
        page.explicitPageLabel = true;
        const parsed = parsePageLabelOrder(c.label);
        if (parsed) {
          page.pageNumberValue = parsed.value;
          page.pageNumberFormat = parsed.kind as NumeralStyle;
        }
      } else {
        const second = spreadSecondLabel(c.label);
        if (second !== undefined) {
          page.pageLabel = second.label;
          page.explicitPageLabel = true;
          if (second.parsed) {
            page.pageNumberValue = second.parsed.value;
            page.pageNumberFormat = second.parsed.kind as NumeralStyle;
          }
        }
      }
    }
  }
}

/** Validate page ids and explicit printed labels across `pages` (#2287):
 *  - `duplicatePageId`: two pages share the same non-empty `page.id`.
 *  - `duplicatePageLabel`: two pages share the same non-empty `pageLabel`
 *    when at least one page sets an explicit label.
 *  - `pageLabelOutOfSequence`: an explicitly labelled numeric/Roman page
 *    breaks monotonic +1 progression relative to the preceding page in the
 *    same numbering kind (transitions between kinds and explicit restarts
 *    are allowed). */
export function pageIdentityWarnings(
  pages: readonly VDTPage[],
  restarts?: readonly number[],
): ContentWarning[] {
  const out: ContentWarning[] = [];
  const restartSet = new Set(restarts ?? []);

  // 1. Duplicate stable page ids
  const seenIds = new Map<string, number>();
  for (const page of pages) {
    const id = page.id;
    if (!id) continue;
    const first = seenIds.get(id);
    if (first !== undefined) {
      const src = page.composed?.attrSources.id;
      out.push({
        kind: 'duplicatePageId',
        id,
        firstPageIndex: first,
        pageIndex: page.index,
        ...(src ? { sourceStart: src.sourceStart, sourceEnd: src.sourceEnd }
          : page.composed ? { sourceStart: page.composed.sourceStart, sourceEnd: page.composed.sourceEnd } : {}),
      });
    } else {
      seenIds.set(id, page.index);
    }
  }

  // 2. Duplicate printed page labels & out-of-sequence checks (only active
  //    when at least one page carries an explicit label, so books using only
  //    `:::numbering` restarts never receive spurious warnings).
  const hasExplicit = pages.some((p) => p.explicitPageLabel);
  if (!hasExplicit) return out;

  const seenLabels = new Map<string, { pageIndex: number; explicit: boolean }>();
  let prevOrder: { kind: ParsedPageLabel['kind']; value: number; label: string; pageIndex: number } | undefined;

  for (const page of pages) {
    const label = page.pageLabel;
    const explicit = page.explicitPageLabel === true;
    const labelSrc = page.composed?.attrSources.label;
    const src = labelSrc
      ? { sourceStart: labelSrc.sourceStart, sourceEnd: labelSrc.sourceEnd }
      : page.composed
        ? { sourceStart: page.composed.sourceStart, sourceEnd: page.composed.sourceEnd }
        : {};

    if (label !== '') {
      const prev = seenLabels.get(label);
      if (prev !== undefined && (explicit || prev.explicit)) {
        out.push({
          kind: 'duplicatePageLabel',
          label,
          firstPageIndex: prev.pageIndex,
          pageIndex: page.index,
          ...src,
        });
      } else {
        seenLabels.set(label, { pageIndex: page.index, explicit });
      }
    }

    if (restartSet.has(page.index)) {
      prevOrder = undefined;
    }

    const parsed = label !== '' ? parsePageLabelOrder(label) : undefined;
    if (parsed) {
      if (
        explicit
        && prevOrder !== undefined
        && prevOrder.kind === parsed.kind
        && parsed.value !== prevOrder.value + 1
      ) {
        out.push({
          kind: 'pageLabelOutOfSequence',
          label,
          previousLabel: prevOrder.label,
          expectedLabel: formatNumeral(prevOrder.value + 1, prevOrder.kind),
          pageIndex: page.index,
          ...src,
        });
      }
      prevOrder = { kind: parsed.kind, value: parsed.value, label, pageIndex: page.index };
    }
  }

  return out;
}
