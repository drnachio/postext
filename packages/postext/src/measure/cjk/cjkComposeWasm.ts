// Rust/WASM fast path for standard CJK horizontal & vertical paragraphs (#2406 Phase 3B).
// Runs unit construction, UAX #50 vertical cell measurement, shared-mark & dash routing,
// punctuation box compression, Han–Latin spacing, JLReq/clreq line breaking, hanging
// punctuation, justification, 孤字 (runt) avoidance, and looseness in two WASM calls
// (`meas_cjk_stage` + `meas_cjk_compose`) over flat TypedArray buffers.
import type { InlineSpan } from '../../parse/index.js';
import type { VDTLine, VDTLineSegment } from '../../vdt.js';
import { createBoundingBox } from '../../vdt.js';
import { readyWasmInstance } from '../../knuthPlass/wasm/engine.js';
import { resolveFontForWasm, type WasmFontSpec } from '../../shaping/fontFileMeasure.js';
import { getMeasureLanguage, measureInkBox, measureInkExtent, normalSpaceWidthFor, onTextWidthCacheClear } from '../canvas.js';
import { isSimpleGraphemes } from '../graphemes.js';
import { fontEm, fontFamilyOf, getMeasureRegion, getMeasureUprightDigits, lineBaselineOffset, measureCentralBaseline } from '../vertical.js';
import { type MeasureBlockOptions, type MeasuredBlock, lineIndentAt, lineInsetsAt, lineMeasure, markInsetLines, uniformMeasureFrom } from '../types.js';
import { getCjkCircledNumbers, getCjkLineBreak, type CjkLineBreakLevel } from './cjkClasses.js';
import { type CjkComposition, DEFAULT_TITLE_MIN_CHARS, joinsDashPairs, routesSharedMarks } from './cjkPunctuation.js';

interface CjkComposeWasmExports {
  memory: WebAssembly.Memory;
  meas_cjk_stage(fontCount: number, textLen: number, spanCount: number, measureCount: number, dashFontCount: number): number;
  meas_cjk_out_info_ptr(): number;
  meas_cjk_compose(fontCount: number, textLen: number, spanCount: number): number;
}

const FONT_U32_STRIDE = 14;
const CJK_SPAN_U32_STRIDE = 4;
const CJK_DASH_F64_STRIDE = 10;
const CJK_EMPTY_SENTINEL = 0xffffffff;
const CJK_CLEAR_FONTS_SENTINEL = 0xffffffff;

const LINE_FLAG_IS_LAST = 1 << 0;
const LINE_FLAG_HAS_SPACE_RATIO = 1 << 1;
const LINE_FLAG_HAS_LIMIT_RATIO = 1 << 2;
const LINE_FLAG_RAGGED = 1 << 3;
const LINE_FLAG_LOOSE = 1 << 4;

const SEG_FLAG_IS_SPACE = 1 << 0;
const SEG_FLAG_AUTOSPACE = 1 << 1;
const SEG_FLAG_BOLD = 1 << 2;
const SEG_FLAG_ITALIC = 1 << 3;
const SEG_FLAG_CAPTION_LABEL = 1 << 4;
const SEG_FLAG_INSERTED = 1 << 5;
const SEG_FLAG_HAS_TRACKING = 1 << 6;
const SEG_FLAG_HAS_INK_OFFSET = 1 << 7;
const SEG_FLAG_HAS_INK_SCALE = 1 << 8;
const SEG_FLAG_HAS_BASELINE_SHIFT = 1 << 9;
const SEG_FLAG_TCY = 1 << 10;
const SEG_FLAG_ORIENT_UPRIGHT = 1 << 11;
const SEG_FLAG_ORIENT_SIDEWAYS = 1 << 12;
const SEG_FLAG_HANGS = 1 << 13;
const SEG_FLAG_TEXT_IN_OUT = 1 << 14;

const REGION_CODE: Readonly<Record<string, number>> = { mainland: 0, taiwan: 1, hongkong: 2, japan: 3 };
const PUNCT_WIDTH_CODE: Readonly<Record<string, number>> = { fullwidth: 0, halfwidth: 1, kaiming: 2, lineEndHalf: 3 };
const HANGING_CODE: Readonly<Record<string, number>> = { none: 0, allow: 1, force: 2 };
const PARA_BRACKET_CODE: Readonly<Record<string, number>> = { indent: 1, half: 2, flush: 3 };
const LEVEL_CODE: Readonly<Record<CjkLineBreakLevel, number>> = {
  none: 0, basic: 1, gb: 2, strict: 3, 'ja-very-strict': 4, 'ja-strict': 5, 'ja-loose': 6,
};

interface DashCache {
  mask: number; centralBaseline: number;
  emInkStart: number; emInkEnd: number; emBoxAscent: number; emBoxDescent: number;
  barInkStart: number; barInkEnd: number; barBoxAscent: number; barBoxDescent: number;
}

interface CjkFontMemoEntry { em: number; spec: WasmFontSpec | null; normalSpaceW: number; dash: DashCache | null }

let cachedInst: WebAssembly.Instance | null = null;
let cachedExports: CjkComposeWasmExports | null = null;
let cachedOutInfoPtr = 0;
let cachedBuf: ArrayBuffer | null = null;
let cachedU16: Uint16Array | null = null;
let cachedU32: Uint32Array | null = null;
let cachedF64: Float64Array | null = null;
let clearHooked = false;

const fontMemo = new Map<string, CjkFontMemoEntry>();
let lastStagedCount = -1; // -1 = unknown/cleared, 0 = empty vertical, 1..4 = staged specs
const lastStagedSpecs: (WasmFontSpec | null)[] = [null, null, null, null];

function resetMemos(): void {
  fontMemo.clear();
  lastStagedCount = -1;
  lastStagedSpecs[0] = lastStagedSpecs[1] = lastStagedSpecs[2] = lastStagedSpecs[3] = null;
}

function getExports(): CjkComposeWasmExports | null {
  const inst = readyWasmInstance();
  if (!inst) return null;
  if (inst !== cachedInst) {
    cachedInst = inst;
    cachedExports = inst.exports as unknown as CjkComposeWasmExports;
    cachedOutInfoPtr = cachedExports.meas_cjk_out_info_ptr();
    cachedBuf = null;
    resetMemos();
    if (!clearHooked) {
      clearHooked = true;
      onTextWidthCacheClear(resetMemos);
    }
  }
  return cachedExports;
}

function refreshViews(x: CjkComposeWasmExports): void {
  const buf = x.memory.buffer;
  if (buf !== cachedBuf) {
    cachedBuf = buf;
    cachedU16 = new Uint16Array(buf);
    cachedU32 = new Uint32Array(buf);
    cachedF64 = new Float64Array(buf);
  }
}

function resolveMemoFont(font: string, lang: string | undefined): CjkFontMemoEntry {
  const key = lang ? `${lang}\0${font}` : font;
  let entry = fontMemo.get(key);
  if (entry === undefined) {
    entry = { em: fontEm(font), spec: resolveFontForWasm(font, lang), normalSpaceW: -1, dash: null };
    if (fontMemo.size > 512) fontMemo.clear();
    fontMemo.set(key, entry);
  }
  return entry;
}

function getDashMetrics(font: string, entry: CjkFontMemoEntry): DashCache {
  if (entry.dash !== null) return entry.dash;
  const emInk = measureInkExtent('\u2014', font);
  const emBox = measureInkBox('\u2014', font);
  const barInk = measureInkExtent('\u2015', font);
  const barBox = measureInkBox('\u2015', font);
  const mask = (emInk ? 1 : 0) | (emBox ? 2 : 0) | (barInk ? 4 : 0) | (barBox ? 8 : 0);
  entry.dash = {
    mask,
    centralBaseline: measureCentralBaseline(fontFamilyOf(font)),
    emInkStart: emInk?.start ?? 0, emInkEnd: emInk?.end ?? 0,
    emBoxAscent: emBox?.ascent ?? 0, emBoxDescent: emBox?.descent ?? 0,
    barInkStart: barInk?.start ?? 0, barInkEnd: barInk?.end ?? 0,
    barBoxAscent: barBox?.ascent ?? 0, barBoxDescent: barBox?.descent ?? 0,
  };
  return entry.dash;
}

function isFastCjkSpan(s: InlineSpan): boolean {
  return (
    s.tab === undefined && s.ref === undefined && s.footnote === undefined
    && s.chip === undefined && s.swatch === undefined && s.math === undefined && s.mathRender === undefined
    && s.ruby === undefined && s.warichu === undefined && s.kunten === undefined
    && !s.codeSpace && !s.fixedSpace && !s.smallCaps && s.script === undefined
    && s.charStyle === undefined && !s.url && s.direction === undefined
    && !s.upright && s.labelTab === undefined
    && s.emphasisMark === undefined && s.properName === undefined
    && s.bookTitle === undefined && s.sideline === undefined
    && (s.links === undefined || s.links.length === 0)
  );
}

function decodeU16(u16: Uint16Array, base: number, len: number): string {
  if (len <= 0) return '';
  if (len === 1) return String.fromCharCode(u16[base]!);
  if (len <= 64) {
    let s = '';
    for (let i = 0; i < len; i++) s += String.fromCharCode(u16[base + i]!);
    return s;
  }
  return String.fromCharCode(...u16.subarray(base, base + len));
}

function stageFont(u32: Uint32Array, f64: Float64Array, uBase: number, fBase: number, slot: number, spec: WasmFontSpec): void {
  const off = uBase + slot * FONT_U32_STRIDE;
  u32[off] = spec.faces.length;
  u32[off + 1] = spec.langId;
  for (let k = 0; k < spec.faces.length; k++) {
    const face = spec.faces[k]!;
    const fo = off + 2 + k * 3;
    u32[fo] = face.fontId;
    u32[fo + 1] = face.upem;
    u32[fo + 2] = face.featId;
  }
  f64[fBase + slot] = spec.px;
}

/**
 * Attempts to compose a standard CJK horizontal or vertical paragraph inside Rust WASM.
 * Returns `null` whenever any span feature, option, grapheme, or font requires the
 * full TypeScript composer.
 */
export function composeCjkWasm(
  spans: readonly InlineSpan[],
  plainText: string,
  normalFont: string,
  boldFont: string,
  italicFont: string,
  boldItalicFont: string,
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
  composition: CjkComposition,
  vertical: boolean,
): MeasuredBlock | null {
  if (options?.labelColumnPx !== undefined || (options?.numberSeams !== undefined && options.numberSeams.length > 0)) {
    return null;
  }
  const x = getExports();
  if (!x) return null;

  const spanCount = spans.length;
  let usedSlotMask = 1;
  for (let i = 0; i < spanCount; i++) {
    const sp = spans[i]!;
    if (!isFastCjkSpan(sp)) return null;
    usedSlotMask |= 1 << ((sp.bold ? 1 : 0) | (sp.italic ? 2 : 0));
  }

  const measureLang = getMeasureLanguage();
  const fontStrings = [normalFont, boldFont, italicFont, boldItalicFont];
  const entries: (CjkFontMemoEntry | null)[] = [null, null, null, null];
  const normalEntry = resolveMemoFont(normalFont, measureLang);
  entries[0] = normalEntry;
  let maxSlot = 0;
  let allWasmFonts = normalEntry.spec !== null;
  if (usedSlotMask !== 1) {
    for (let s = 1; s < 4; s++) {
      if ((usedSlotMask & (1 << s)) === 0) continue;
      const e = resolveMemoFont(fontStrings[s]!, measureLang);
      entries[s] = e;
      maxSlot = s;
      if (e.spec === null) allWasmFonts = false;
    }
  }
  // Horizontal composition always requires HarfBuzz font specs; vertical pure-CJK text
  // can still run without them (Rust falls back cleanly if a sideways run is encountered).
  if (!vertical && !allWasmFonts) return null;
  const fontCount = maxSlot + 1;

  // Compute ALL host/HarfBuzz-touching metrics BEFORE `meas_cjk_stage` so WASM
  // memory cannot grow and detach TypedArray views between stage and compose!
  const textAlign = options?.textAlign ?? 'left';
  const justify = textAlign === 'justify';
  const letterSpacingPx = options?.letterSpacingPx ?? 0;
  const em = normalEntry.em;
  const trackingCap = options?.justifyTrackingPx && options.justifyTrackingPx > 0 ? Math.min(em / 2, options.justifyTrackingPx) : em / 2;
  let normalSpace = 0;
  if (justify) {
    if (normalEntry.normalSpaceW < 0) normalEntry.normalSpaceW = normalSpaceWidthFor(normalFont);
    normalSpace = normalEntry.normalSpaceW + letterSpacingPx;
  }
  const hasDash = plainText.indexOf('\u2014') >= 0 || plainText.indexOf('\u2015') >= 0;
  let dashCaches: (DashCache | null)[] | undefined;
  if (hasDash) {
    dashCaches = new Array(fontCount);
    for (let s = 0; s < fontCount; s++) {
      dashCaches[s] = getDashMetrics(fontStrings[s]!, entries[s] ?? normalEntry);
    }
  }
  const baselineOffset = lineBaselineOffset(lineHeightPx, normalFont);

  // Determine whether we need to stage font specs into WASM.
  let stageFontCount = 0;
  if (!allWasmFonts) {
    if (lastStagedCount !== 0) {
      stageFontCount = CJK_CLEAR_FONTS_SENTINEL;
    }
  } else {
    let fontsSame = fontCount === lastStagedCount;
    if (fontsSame) {
      for (let s = 0; s < fontCount; s++) {
        const spec = (entries[s] ?? normalEntry).spec;
        if (spec !== lastStagedSpecs[s]) {
          fontsSame = false;
          break;
        }
      }
    }
    stageFontCount = fontsSame ? 0 : fontCount;
  }

  const uniformFrom = uniformMeasureFrom(options?.restWidths, options?.lineIndentsPx, options?.lineInsets);
  const measureCount = uniformFrom + 1;
  const textLen = plainText.length;

  const stageInfoPtr = x.meas_cjk_stage(stageFontCount, textLen, spanCount, measureCount, fontCount);
  refreshViews(x);

  const u16 = cachedU16!;
  const u32 = cachedU32!;
  const f64 = cachedF64!;

  const sb = stageInfoPtr >>> 2;
  const tBase = u32[sb]! >>> 1;
  const fuBase = u32[sb + 1]! >>> 2;
  const ffBase = u32[sb + 2]! >>> 3;
  const spBase = u32[sb + 3]! >>> 2;
  const mBase = u32[sb + 4]! >>> 3;
  const iBase = u32[sb + 5]! >>> 3;
  const dBase = u32[sb + 6]! >>> 3;
  const pu = u32[sb + 7]! >>> 2;
  const pf = u32[sb + 8]! >>> 3;

  // Single pass over plainText: copy UTF-16 + detect complex graphemes.
  let maybeComplex = false;
  for (let i = 0; i < textLen; i++) {
    const c = plainText.charCodeAt(i);
    u16[tBase + i] = c;
    if (c < 0x0300) {
      if (c === 0x0d && i + 1 < textLen && plainText.charCodeAt(i + 1) === 0x0a) return null;
      continue;
    }
    if (c >= 0x4e00 && c <= 0x9fff) continue;
    if (c >= 0x3000 && c <= 0x4dbf && (c < 0x302a || c > 0x302f) && c !== 0x3099 && c !== 0x309a) continue;
    if (c >= 0xff00 && c <= 0xffef) continue;
    if (c >= 0x2000 && c <= 0x206f && c !== 0x200d) continue;
    if (c >= 0xd800 && c <= 0xdfff) return null;
    maybeComplex = true;
  }
  if (maybeComplex && !isSimpleGraphemes(plainText)) return null;

  // Stage font specs if needed.
  if (stageFontCount === CJK_CLEAR_FONTS_SENTINEL) {
    lastStagedCount = 0;
    lastStagedSpecs[0] = lastStagedSpecs[1] = lastStagedSpecs[2] = lastStagedSpecs[3] = null;
  } else if (stageFontCount > 0) {
    for (let s = 0; s < fontCount; s++) {
      const spec = (entries[s] ?? normalEntry).spec!;
      stageFont(u32, f64, fuBase, ffBase, s, spec);
      lastStagedSpecs[s] = spec;
    }
    lastStagedCount = fontCount;
  }

  // Stage per-font em & (when text holds —/―) pre-computed dash ink metrics.
  let dashMask = 0;
  for (let s = 0; s < fontCount; s++) {
    const e = entries[s] ?? normalEntry;
    const db = dBase + s * CJK_DASH_F64_STRIDE;
    f64[db] = e.em;
    if (dashCaches !== undefined) {
      const dm = dashCaches[s]!;
      dashMask |= (dm.mask & 0xf) << (s * 4);
      f64[db + 1] = dm.centralBaseline;
      f64[db + 2] = dm.emInkStart;
      f64[db + 3] = dm.emInkEnd;
      f64[db + 4] = dm.emBoxAscent;
      f64[db + 5] = dm.emBoxDescent;
      f64[db + 6] = dm.barInkStart;
      f64[db + 7] = dm.barInkEnd;
      f64[db + 8] = dm.barBoxAscent;
      f64[db + 9] = dm.barBoxDescent;
    } else {
      f64[db + 1] = 0;
    }
  }

  // Stage spans.
  let cursor = 0;
  for (let i = 0; i < spanCount; i++) {
    const sp = spans[i]!;
    const len = sp.text.length;
    const slot = (sp.bold ? 1 : 0) | (sp.italic ? 2 : 0);
    let orient = 0;
    if (vertical && (sp.combineUpright || sp.orientation)) {
      if (sp.orientation === 'sideways' && !sp.combineUpright) orient = 3;
      else if (sp.combineUpright) orient = 1;
      else orient = 2;
    }
    const packedFlags =
      slot
      | (sp.bold ? 1 << 8 : 0)
      | (sp.italic ? 1 << 9 : 0)
      | (sp.captionLabel ? 1 << 10 : 0)
      | (sp.inserted ? 1 << 11 : 0)
      | (orient << 12);
    const styleKey =
      (sp.bold ? 1 : 0)
      | (sp.italic ? 2 : 0)
      | (sp.captionLabel ? 4 : 0)
      | (sp.inserted ? 8 : 0);
    const o = spBase + i * CJK_SPAN_U32_STRIDE;
    u32[o] = cursor;
    u32[o + 1] = len;
    u32[o + 2] = packedFlags;
    u32[o + 3] = styleKey;
    cursor += len;
  }

  // Stage per-line measures & indents.
  const hasInsets = (options?.lineInsets?.length ?? 0) > 0;
  const rawIndent0 = lineIndentAt(options, 0);
  for (let l = 0; l < measureCount; l++) {
    const inset = hasInsets ? lineInsetsAt(options?.lineInsets, l) : undefined;
    const indent = lineIndentAt(options, l) + (inset ? inset.start : 0);
    const measure = lineMeasure(maxWidthPx, options?.restWidths, l) - (inset ? inset.end : 0) - indent;
    f64[mBase + l] = measure;
    f64[iBase + l] = indent;
  }

  const level = options?.cjkLineBreak ?? getCjkLineBreak();
  const keepAll = options?.cjkWordBreak !== undefined ? options.cjkWordBreak === 'keep-all' : composition.keepAll === true;
  const routeMode = routesSharedMarks(composition, plainText) ? 1 : joinsDashPairs(composition, plainText) ? 2 : 0;

  const latinSpacingIsPx = composition.latinSpacing.px !== undefined;
  const latinSpacingVal = latinSpacingIsPx ? composition.latinSpacing.px! : (composition.latinSpacing.em ?? 0);

  let flagsBits = 0;
  if (vertical) flagsBits |= 1 << 0;
  if (composition.compressAdjacent) flagsBits |= 1 << 1;
  if (composition.trimLineStart) flagsBits |= 1 << 2;
  if (latinSpacingIsPx) flagsBits |= 1 << 3;
  if (composition.spaceAfterQuestion) flagsBits |= 1 << 4;
  if (keepAll) flagsBits |= 1 << 5;
  if (getCjkCircledNumbers()) flagsBits |= 1 << 6;
  if (composition.latinSpacingEdge === 'western') flagsBits |= 1 << 7;
  if (composition.gridFullLines) flagsBits |= 1 << 8;
  if (justify) flagsBits |= 1 << 9;

  const vertRegion = vertical ? getMeasureRegion() : 'mainland';
  const packedEnums =
    (REGION_CODE[composition.region] ?? 0)
    | ((PUNCT_WIDTH_CODE[composition.punctuationWidth] ?? 0) << 4)
    | ((HANGING_CODE[composition.hangingPunctuation] ?? 0) << 8)
    | ((composition.paragraphStartBracket ? (PARA_BRACKET_CODE[composition.paragraphStartBracket] ?? 0) : 0) << 12)
    | ((LEVEL_CODE[level] ?? 2) << 16)
    | ((REGION_CODE[vertRegion] ?? 0) << 20)
    | ((getMeasureUprightDigits() & 0xf) << 24)
    | (routeMode << 28);

  u32[pu] = flagsBits;
  u32[pu + 1] = packedEnums;
  u32[pu + 2] = composition.titleMinChars ?? DEFAULT_TITLE_MIN_CHARS;
  u32[pu + 3] = (options?.looseness ?? 0) >>> 0;
  u32[pu + 4] = options?.labelLength ?? 0;
  u32[pu + 5] = measureCount;
  u32[pu + 6] = fontCount;
  u32[pu + 7] = dashMask;

  f64[pf] = latinSpacingVal;
  f64[pf + 1] = letterSpacingPx;
  f64[pf + 2] = em;
  f64[pf + 3] = trackingCap;
  f64[pf + 4] = normalSpace;
  f64[pf + 5] = options?.runtPenalty ?? 0;
  f64[pf + 6] = rawIndent0;
  f64[pf + 7] = 0;

  const lineCount = x.meas_cjk_compose(stageFontCount, textLen, spanCount) >>> 0;
  if (lineCount === 0) return null;
  if (lineCount === CJK_EMPTY_SENTINEL) return { lines: [], totalHeight: 0 };

  refreshViews(x);
  const ou16 = cachedU16!;
  const ou32 = cachedU32!;
  const of64 = cachedF64!;

  const infoBase = cachedOutInfoPtr >>> 2;
  const linesU32Base = ou32[infoBase]! >>> 2;
  const linesF64Base = ou32[infoBase + 1]! >>> 3;
  const segsU32Base = ou32[infoBase + 2]! >>> 2;
  const segsF64Base = ou32[infoBase + 3]! >>> 3;
  const outTextBase = ou32[infoBase + 4]! >>> 1;

  const lines: VDTLine[] = new Array(lineCount);

  for (let li = 0; li < lineCount; li++) {
    const lu = linesU32Base + li * 3;
    const lf = linesF64Base + li * 4;
    const segStart = ou32[lu]!;
    const segCount = ou32[lu + 1]!;
    const lFlags = ou32[lu + 2]!;

    const segments: VDTLineSegment[] = new Array(segCount);
    let lineText = '';
    let contigStart = -1;
    let contigEnd = -1;
    let contiguous = segCount > 0;

    for (let si = 0; si < segCount; si++) {
      const idx = segStart + si;
      const su = segsU32Base + idx * 3;
      const sf = segsF64Base + idx * 5;
      const tStart = ou32[su]!;
      const tLen = ou32[su + 1]!;
      const sFlags = ou32[su + 2]!;
      const segW = of64[sf]!;
      const inOut = (sFlags & SEG_FLAG_TEXT_IN_OUT) !== 0;
      const segText = tLen === 0
        ? ''
        : inOut
          ? decodeU16(ou16, outTextBase + tStart, tLen)
          : plainText.slice(tStart, tStart + tLen);

      let seg: VDTLineSegment;
      if ((sFlags & SEG_FLAG_IS_SPACE) !== 0) {
        seg = (sFlags & SEG_FLAG_AUTOSPACE) !== 0
          ? { kind: 'space', text: segText, width: segW, autospace: true }
          : { kind: 'space', text: segText, width: segW };
      } else {
        seg = {
          kind: 'text',
          text: segText,
          width: segW,
          bold: (sFlags & SEG_FLAG_BOLD) !== 0 || undefined,
          italic: (sFlags & SEG_FLAG_ITALIC) !== 0 || undefined,
        };
        if ((sFlags & SEG_FLAG_CAPTION_LABEL) !== 0) seg.captionLabel = true;
        if ((sFlags & SEG_FLAG_INSERTED) !== 0) seg.inserted = true;
        if ((sFlags & SEG_FLAG_HAS_TRACKING) !== 0) seg.tracking = of64[sf + 1]!;
        if ((sFlags & SEG_FLAG_HAS_INK_OFFSET) !== 0) seg.inkOffset = of64[sf + 2]!;
        if ((sFlags & SEG_FLAG_TCY) !== 0) seg.tcy = true;
        else if ((sFlags & SEG_FLAG_ORIENT_UPRIGHT) !== 0) seg.orientation = 'upright';
        else if ((sFlags & SEG_FLAG_ORIENT_SIDEWAYS) !== 0) seg.orientation = 'sideways';
        if ((sFlags & SEG_FLAG_HAS_INK_SCALE) !== 0) seg.inkScale = of64[sf + 3]!;
        if ((sFlags & SEG_FLAG_HAS_BASELINE_SHIFT) !== 0) seg.baselineShift = of64[sf + 4]!;
        if ((sFlags & SEG_FLAG_HANGS) !== 0) seg.hangs = true;
      }

      if (contiguous) {
        if (tLen === 0) {
          // Empty autospace contributes nothing to lineText.
        } else if (inOut) {
          lineText = (contigStart >= 0 ? plainText.slice(contigStart, contigEnd) : '') + segText;
          contiguous = false;
        } else if (contigStart < 0) {
          contigStart = tStart;
          contigEnd = tStart + tLen;
        } else if (tStart === contigEnd) {
          contigEnd = tStart + tLen;
        } else {
          lineText = plainText.slice(contigStart, contigEnd) + segText;
          contiguous = false;
        }
      } else {
        lineText += segText;
      }
      segments[si] = seg;
    }
    if (contiguous && contigStart >= 0) {
      lineText = plainText.slice(contigStart, contigEnd);
    }

    const y = li * lineHeightPx;
    const line: VDTLine = {
      text: lineText,
      bbox: createBoundingBox(of64[lf]!, y, of64[lf + 1]!, lineHeightPx),
      baseline: y + baselineOffset,
      hyphenated: false,
      segments,
      isLastLine: (lFlags & LINE_FLAG_IS_LAST) !== 0,
      cjkComposed: true,
    };
    if ((lFlags & LINE_FLAG_HAS_SPACE_RATIO) !== 0) {
      line.justifiedSpaceRatio = of64[lf + 2]!;
      if ((lFlags & LINE_FLAG_HAS_LIMIT_RATIO) !== 0) line.justifiedSpaceLimitRatio = of64[lf + 3]!;
    }
    if ((lFlags & LINE_FLAG_LOOSE) !== 0) {
      line.ragged = true;
      line.cjkLoose = true;
    } else if ((lFlags & LINE_FLAG_RAGGED) !== 0) {
      line.ragged = true;
    }
    lines[li] = line;
  }

  markInsetLines(lines, maxWidthPx, options);
  return { lines, totalHeight: lineCount * lineHeightPx };
}
