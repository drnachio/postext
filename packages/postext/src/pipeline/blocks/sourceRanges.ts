// Per-line source ranges: where each line of a measured block stands in
// the block's plain text and in the markdown source (moved out of
// `buildHelpers.ts`, which re-exports it).
import type { ContentBlock } from '../../parse/index.js';
import type { MeasuredBlock } from '../../measure/index.js';
import { writtenText } from '../../measure/rtl/kashida.js';
import { GEMINATE_DOT, endsInsideGeminate } from '../../measure/geminate.js';
import { editingSeparator } from './editingLines.js';
import { INLINE_CODE_CHIP_STYLE } from '../../vdt/segments.js';

const SOFT_HYPHEN_CODE = 0xad;
const ZERO_WIDTH_SPACE_CODE = 0x200b;
const HYPHEN_CODE = 0x2d;

/** Fast char-code check matching `((/\s/.test(ch) && ch !== '\u3000') || ch === '\u00AD' || ch === '\u200B')`. */
function isSkipSeparatorCode(c: number): boolean {
  if (c === 0x20) return true;
  if (c > 0x20 && c < 0x00a0) return false;
  if (c >= 0x0600 && c < 0x1680) return false;
  if (c >= 0x4e00 && c <= 0x9fff) return false;
  return (c >= 0x09 && c <= 0x0d) || c === 0x00a0 || c === 0x00ad
    || c === 0x1680 || (c >= 0x2000 && c <= 0x200b) || c === 0x2028 || c === 0x2029
    || c === 0x202f || c === 0x205f || c === 0xfeff;
}

/** A separator which may still be printed at the start of the next
 *  line. Ordinary collapsed ASCII white space and forced line breaks
 *  are consumed. Editing mode handles typed ASCII spaces separately. */
function mayOpenLine(c: number): boolean {
  return c === 0x09 || (c >= 0x00a0 && c !== 0x2028 && c !== 0x2029);
}

/** What a reference or a note's call counts as in a line's units (see
 *  `stampSourceRanges`): a noncharacter, which no plain text holds. */
const REF_UNIT = '\uFFFF';

/** ASCII punctuation: what a backslash may escape (CommonMark). */
const ESCAPABLE_RE = /[!-/:-@[-`{-~]/;

/** Length of `writtenText(seg)` without allocating a stripped string. */
function writtenTextLength(seg: { text: string; kashida?: number[] }): number {
  const at = seg.kashida;
  const text = seg.text;
  if (!at || at.length === 0) return text.length;
  let removed = 0;
  let from = 0;
  for (let k = 0; k < at.length; k++) {
    const idx = at[k]!;
    if (idx < from || idx >= text.length) break;
    removed++;
    from = idx + 1;
  }
  return text.length - removed;
}

/**
 * Stamps `plainStart` / `plainEnd` / `sourceStart` / `sourceEnd` on every line
 * of `measured`, accounting for any heading-number prefix that prepends chars
 * with no source. `source` is the markdown the block's offsets index (the
 * body, before `bodyOffset`): with it, a line that opens with a backslash
 * escape (`\$40`) starts at the backslash, which the plain text does not
 * print (EF-178). A block's `sourceMap` maps the escaped character itself.
 */
export function stampSourceRanges(
  measured: MeasuredBlock,
  rawBlock: ContentBlock,
  contentBlock: ContentBlock,
  bodyOffset: number,
  source?: string,
): { prefixLen: number; absoluteSourceMap: number[] } {
  const blockSrcStart = rawBlock.sourceStart + bodyOffset;
  // Past the text: the block's end, or where the line a final forced
  // break opens stands in a paragraph the layout composed (#1867).
  const blockSrcEnd = (rawBlock.breakEnd ?? rawBlock.sourceEnd) + bodyOffset;
  const srcMap = rawBlock.sourceMap;
  const prefixLen = contentBlock.text.length - rawBlock.text.length;

  const plainToSrc = (p: number): number => {
    const idx = p - prefixLen;
    if (idx <= 0) return blockSrcStart;
    if (idx >= srcMap.length) return blockSrcEnd;
    return srcMap[idx]! + bodyOffset;
  };
  /** Where plain character `p` starts in the source: at the backslash of an
   *  escape (`\$`), which the plain text skips, unless the character before
   *  it is written with that backslash. Line boundaries fall there, so a
   *  line that opens with an escape covers its backslash and the line before
   *  it stops short of it. */
  const plainToSrcStart = (p: number): number => {
    const idx = p - prefixLen;
    if (source === undefined || idx <= 0 || idx >= srcMap.length) return plainToSrc(p);
    const at = srcMap[idx]!;
    const escaped = at > 0 && source[at - 1] === '\\' && srcMap[idx - 1]! < at - 1 && ESCAPABLE_RE.test(source[at] ?? '');
    return (escaped ? at - 1 : at) + bodyOffset;
  };

  // The block's plain text (heading prefix included): what the lines' plain
  // offsets index, and what tells a hyphen or a separator the break added
  // from one the source carries.
  const plain = contentBlock.text;
  const plainLen = plain.length;
  // Print flattens manual title breaks to spaces (#2623). The word
  // breaker can merge adjacent ones, whereas a marked run can paint
  // both. Skip a repeated separator only when the line did omit it.
  const adjacent = rawBlock.type === 'heading' && !rawBlock.editing && rawBlock.text.includes('\u2028\u2028');
  const repeatedBreak = (at: number): boolean =>
    adjacent && plain[at] === ' ' && rawBlock.text[at - prefixLen] === '\u2028' &&
    rawBlock.text[at - prefixLen - 1] === '\u2028';
  const plainHasUnprinted = adjacent || plain.includes('\u00AD') || plain.includes('\u200B');
  let cumPlain = 0;
  const lines = measured.lines;
  const lastLineIdx = lines.length - 1;
  /** The first unit of `line` (only queried when a line ends right before a
   *  character space, tab or discretionary separator). */
  const firstUnitOf = (line: MeasuredBlock['lines'][number]): string | undefined => {
    const segs = line.segments;
    if (!segs || segs.length === 0) return line.text[0];
    for (let s = 0; s < segs.length; s++) {
      const seg = segs[s]!;
      // Brackets the layout added (a book title's 《》, a warichu note's)
      // are no plain text. A leader (#622) is no character either.
      if (seg.refContinues || seg.inserted || seg.leader) continue;
      if (seg.refResourceId !== undefined || seg.footnoteId !== undefined) return REF_UNIT;
      // Tatweels kashida justification inserted are no plain text.
      const text = writtenText(seg);
      if (text.length > 0) return text[0];
    }
    return undefined;
  };
  for (let li = 0; li < lines.length; li++) {
    const line = lines[li]!;
    // Walk the plain text along the line directly across `line.segments`
    // without concatenating a per-line units string (#784, #1631, #2342).
    let i = cumPlain;
    const breakHyphen = line.hyphenated === true;
    // The characters of the line's range it does not print (#1815), from
    // the line's start: the geometry gives them no width.
    let unprinted: number[] | undefined;
    const segs = line.segments;
    if (!segs || segs.length === 0) {
      const units = line.text;
      if (!plainHasUnprinted && !breakHyphen && !line.repeatedHyphen && !units.includes('\u00AD') && !units.includes('\u200B')) {
        i += units.length;
      } else {
        const lastUnit = units.length - 1;
        for (let u = line.repeatedHyphen && units.charCodeAt(0) === HYPHEN_CODE ? 1 : 0; u <= lastUnit; u++) {
          const c = units.charCodeAt(u);
          let p = plain.charCodeAt(i);
          if ((c === SOFT_HYPHEN_CODE || c === ZERO_WIDTH_SPACE_CODE) && c !== p) continue;
          while (c !== p && (p === SOFT_HYPHEN_CODE || p === ZERO_WIDTH_SPACE_CODE || repeatedBreak(i))) {
            (unprinted ??= []).push(i - cumPlain);
            p = plain.charCodeAt(++i);
          }
          if (u === lastUnit && breakHyphen && c === HYPHEN_CODE && p !== HYPHEN_CODE) {
            if (plain[i] === GEMINATE_DOT && endsInsideGeminate(plain.slice(i - 1, i + 1))) i++;
            break;
          }
          i++;
        }
      }
    } else if (!plainHasUnprinted && !line.repeatedHyphen) {
      let lastSeg = -1;
      let lastSegText: string | undefined;
      if (breakHyphen) {
        for (let s = segs.length - 1; s >= 0; s--) {
          const seg = segs[s]!;
          if (seg.refContinues || seg.inserted || seg.leader) continue;
          if (seg.refResourceId !== undefined || seg.footnoteId !== undefined) {
            lastSeg = s;
            break;
          }
          const wt = writtenText(seg);
          if (wt.length > 0) {
            lastSeg = s;
            lastSegText = wt;
            break;
          }
        }
      }
      const endSeg = breakHyphen ? lastSeg : segs.length - 1;
      for (let s = 0; s <= endSeg; s++) {
        const seg = segs[s]!;
        if (seg.refContinues || seg.inserted || seg.leader) continue;
        if (seg.refResourceId !== undefined || seg.footnoteId !== undefined) {
          i++;
          continue;
        }
        const rawText = seg.text;
        const cleanSeg = !rawText.includes('\u00AD') && !rawText.includes('\u200B');
        if (!breakHyphen || s !== lastSeg) {
          if (cleanSeg) {
            i += writtenTextLength(seg);
          } else {
            const segText = writtenText(seg);
            for (let k = 0; k < segText.length; k++) {
              const c = segText.charCodeAt(k);
              if (c !== SOFT_HYPHEN_CODE && c !== ZERO_WIDTH_SPACE_CODE) i++;
            }
          }
        } else {
          const segText = lastSegText!;
          const segLen = segText.length;
          if (cleanSeg) {
            i += segLen - 1;
            const c = segText.charCodeAt(segLen - 1);
            if (c === HYPHEN_CODE && plain.charCodeAt(i) !== HYPHEN_CODE) {
              if (plain[i] === GEMINATE_DOT && endsInsideGeminate(plain.slice(i - 1, i + 1))) i++;
            } else {
              i++;
            }
          } else {
            for (let k = 0; k < segLen; k++) {
              const c = segText.charCodeAt(k);
              if (c === SOFT_HYPHEN_CODE || c === ZERO_WIDTH_SPACE_CODE) continue;
              if (k === segLen - 1 && c === HYPHEN_CODE && plain.charCodeAt(i) !== HYPHEN_CODE) {
                if (plain[i] === GEMINATE_DOT && endsInsideGeminate(plain.slice(i - 1, i + 1))) i++;
                break;
              }
              i++;
            }
          }
        }
      }
    } else {
      let lastSeg = -1;
      let lastSegText: string | undefined;
      for (let s = segs.length - 1; s >= 0; s--) {
        const seg = segs[s]!;
        if (seg.refContinues || seg.inserted || seg.leader) continue;
        if (seg.refResourceId !== undefined || seg.footnoteId !== undefined) {
          lastSeg = s;
          break;
        }
        const wt = writtenText(seg);
        if (wt.length > 0) {
          lastSeg = s;
          lastSegText = wt;
          break;
        }
      }
      let isFirst = true;
      for (let s = 0; s <= lastSeg; s++) {
        const seg = segs[s]!;
        if (seg.refContinues || seg.inserted || seg.leader) continue;
        if (seg.refResourceId !== undefined || seg.footnoteId !== undefined) {
          isFirst = false;
          let p = plain.charCodeAt(i);
          while (p === SOFT_HYPHEN_CODE || p === ZERO_WIDTH_SPACE_CODE || repeatedBreak(i)) {
            (unprinted ??= []).push(i - cumPlain);
            p = plain.charCodeAt(++i);
          }
          i++;
          continue;
        }
        const segText = s === lastSeg && lastSegText !== undefined ? lastSegText : writtenText(seg);
        const segLen = segText.length;
        const isLastSeg = s === lastSeg;
        for (let k = 0; k < segLen; k++) {
          const c = segText.charCodeAt(k);
          if (isFirst) {
            isFirst = false;
            if (line.repeatedHyphen && c === HYPHEN_CODE) continue;
          }
          let p = plain.charCodeAt(i);
          if ((c === SOFT_HYPHEN_CODE || c === ZERO_WIDTH_SPACE_CODE) && c !== p) continue;
          while (c !== p && (p === SOFT_HYPHEN_CODE || p === ZERO_WIDTH_SPACE_CODE || repeatedBreak(i))) {
            (unprinted ??= []).push(i - cumPlain);
            p = plain.charCodeAt(++i);
          }
          if (isLastSeg && k === segLen - 1 && breakHyphen && c === HYPHEN_CODE && p !== HYPHEN_CODE) {
            if (plain[i] === GEMINATE_DOT && endsInsideGeminate(plain.slice(i - 1, i + 1))) i++;
            break;
          }
          i++;
        }
      }
    }
    line.plainStart = cumPlain;
    line.plainEnd = i;
    if (unprinted) line.unprinted = unprinted;
    else if (line.unprinted) delete line.unprinted;
    // Advance past the separator the break consumed.
    let skipSeparator = 0;
    let keepsNextUnit = false;
    if (li !== lastLineIdx) {
      const nextSegs = lines[li + 1]!.segments;
      if (nextSegs) {
        for (let s = 0; s < nextSegs.length; s++) {
          const seg = nextSegs[s]!;
          if (!seg.inserted && !seg.leader) {
            // A literal leading space in a code box travels with the box.
            // Skipping it here would count it again on the next line and
            // shift every subsequent source range (#2579). An outside
            // separator is still consumed when it precedes the box.
            keepsNextUnit = seg.refContinues === true ||
              (seg.chip?.styleId === INLINE_CODE_CHIP_STYLE && seg.text[0] === ' ' &&
                plain[i] === ' ' && plain[i + 1] !== ' ');
            break;
          }
        }
      }
      if (!keepsNextUnit && i < plainLen) {
        const afterCode = plain.charCodeAt(i);
        if (isSkipSeparatorCode(afterCode)) {
          if (afterCode === ZERO_WIDTH_SPACE_CODE || afterCode === SOFT_HYPHEN_CODE) {
            // A wrap can consume both an invisible opportunity and the
            // following separator (#2480). Keep a space on the next line
            // when the measurer actually placed it there.
            let at = i + 1;
            while (at < plainLen && (plain.charCodeAt(at) === ZERO_WIDTH_SPACE_CODE || plain.charCodeAt(at) === SOFT_HYPHEN_CODE)) at++;
            if (at < plainLen && isSkipSeparatorCode(plain.charCodeAt(at)) && firstUnitOf(lines[li + 1]!) !== plain[at]) at++;
            skipSeparator = at - i;
          } else if (!mayOpenLine(afterCode) || firstUnitOf(lines[li + 1]!) !== plain[i]) {
            // A tab (#2519) or character space (#2540) may start the
            // next line, even when it is the only character there.
            skipSeparator = 1;
          }
        }
      }
    }
    if (adjacent && skipSeparator && firstUnitOf(lines[li + 1]!) !== ' ') {
      while (repeatedBreak(i + skipSeparator)) skipSeparator++;
    }
    // A block of the editing layout (#1788) keeps every space typed: the
    // ones after a line, and the forced break after them, are not the
    // next line's.
    const typed = rawBlock.editing && li !== lastLineIdx && !keepsNextUnit ? editingSeparator(plain, line.plainEnd) : undefined;
    cumPlain = line.plainEnd + (typed ?? skipSeparator);
    line.sourceStart = plainToSrcStart(line.plainStart);
    line.sourceEnd = plainToSrcStart(line.plainEnd);
  }

  let absoluteSourceMap: number[];
  if (bodyOffset === 0) {
    absoluteSourceMap = srcMap.slice();
  } else {
    const n = srcMap.length;
    absoluteSourceMap = new Array<number>(n);
    for (let k = 0; k < n; k++) absoluteSourceMap[k] = srcMap[k]! + bodyOffset;
  }
  return { prefixLen, absoluteSourceMap };
}
