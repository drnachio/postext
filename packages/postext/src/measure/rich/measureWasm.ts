// Unified Rust/WASM fast path for standard rich/RTL paragraphs (#2406 Phase 3A).
// Runs BiDi resolution, tokenization, word measurement, TeX/Liang hyphenation,
// Knuth–Plass (or greedy) line breaking, BiDi line ordering, and Arabic kashida
// justification in two WASM calls (`meas_rp_stage` + `meas_rp_measure`) over
// flat TypedArray buffers, sharing `WordMeasureCache` with the Arabic marks pass.
import type { InlineSpan } from '../../parse/index.js';
import type { VDTLine, VDTLineSegment } from '../../vdt.js';
import { createBoundingBox } from '../../vdt.js';
import { readyWasmInstance } from '../../knuthPlass/wasm/engine.js';
import { MAX_RUN } from '../../knuthPlass/breakpoints/rules.js';
import { resolveFontForWasm, type WasmFontSpec } from '../../shaping/fontFileMeasure.js';
import { activeWasmHyphenDict } from '../../hyphenation/hyphenate.js';
import { getMeasureLanguage, normalSpaceWidthFor, onTextWidthCacheClear } from '../canvas.js';
import { getMeasureDirection, getMeasureArabicNumbers } from '../rtl/bidiLines.js';
import { getMeasureScriptContext, faceReadsScript, type ScriptContext } from '../script.js';
import { measuringVertically, lineBaselineOffset } from '../vertical.js';
import { raggedStretchPx, getSlashBreaks } from '../breakRules.js';
import { hasWordListScript } from '../wordLists/index.js';
import { type MeasureBlockOptions, type MeasuredBlock, lineStartAt, lineWidthAt, uniformMeasureFrom, markInsetLines } from '../types.js';
import { hasKpHooks } from './singleLine.js';

interface RichMeasureWasmExports {
  memory: WebAssembly.Memory;
  meas_rp_stage(fontCount: number, textLen: number, spanCount: number, widthCount: number, avoidCount: number): number;
  meas_rp_out_info_ptr(): number;
  meas_rp_measure(fontCount: number, textLen: number, spanCount: number, hyphenDict: number): number;
}

const FONT_U32_STRIDE = 14;
const RP_SPAN_U32_STRIDE = 3;

const LINE_FLAG_HYPHENATED = 1 << 0;
const LINE_FLAG_HARD_HYPHEN = 1 << 1;
const LINE_FLAG_IS_LAST = 1 << 2;
const LINE_FLAG_HAS_SPACE_RATIO = 1 << 3;
const LINE_FLAG_HAS_LIMIT_RATIO = 1 << 4;
const LINE_FLAG_HAS_LETTER_SPACING = 1 << 5;
const LINE_FLAG_REVERSED_ORDER = 1 << 6;
const LINE_FLAG_HAS_KASHIDA = 1 << 7;

const SEG_FLAG_IS_SPACE = 1 << 0;
const SEG_FLAG_BOLD = 1 << 1;
const SEG_FLAG_ITALIC = 1 << 2;
const SEG_FLAG_RTL = 1 << 3;
const SEG_FLAG_TEXT_IN_OUT = 1 << 4;

const EMPTY_PARAGRAPH_SENTINEL = 0xffffffff;

const SCRIPT_CODE_MAP: Readonly<Record<ScriptContext, number>> = {
  Latn: 1, Grek: 2, Cyrl: 3, Arab: 4, Hebr: 5, Hani: 6,
};
const SCRIPT_TAG_LIST: readonly (ScriptContext | undefined)[] = [
  undefined, 'Latn', 'Grek', 'Cyrl', 'Arab', 'Hebr', 'Hani',
];
const KASHIDA_PRESET_MAP: Readonly<Record<string, number>> = {
  naskh: 0, simple: 1, nastaliq: 2,
};

interface FontMemoEntry {
  spec: WasmFontSpec | null;
  faceReads: boolean;
  spaceW: number;
}

let cachedInst: WebAssembly.Instance | null = null;
let cachedExports: RichMeasureWasmExports | null = null;
let cachedOutInfoPtr = 0;
let cachedBuf: ArrayBuffer | null = null;
let cachedU16: Uint16Array | null = null;
let cachedU32: Uint32Array | null = null;
let cachedF64: Float64Array | null = null;
let clearHooked = false;

const fontMemo = new Map<string, FontMemoEntry>();
let lastStagedCount = 0;
const lastStagedSpecs: (WasmFontSpec | null)[] = [null, null, null, null];

function resetMemos(): void {
  fontMemo.clear();
  lastStagedCount = 0;
  lastStagedSpecs[0] = lastStagedSpecs[1] = lastStagedSpecs[2] = lastStagedSpecs[3] = null;
}

function getExports(): RichMeasureWasmExports | null {
  const inst = readyWasmInstance();
  if (!inst) return null;
  if (inst !== cachedInst) {
    cachedInst = inst;
    cachedExports = inst.exports as unknown as RichMeasureWasmExports;
    cachedOutInfoPtr = cachedExports.meas_rp_out_info_ptr();
    cachedBuf = null;
    resetMemos();
    if (!clearHooked) {
      clearHooked = true;
      onTextWidthCacheClear(resetMemos);
    }
  }
  return cachedExports;
}

function refreshViews(x: RichMeasureWasmExports): void {
  const buf = x.memory.buffer;
  if (buf !== cachedBuf) {
    cachedBuf = buf;
    cachedU16 = new Uint16Array(buf);
    cachedU32 = new Uint32Array(buf);
    cachedF64 = new Float64Array(buf);
  }
}

function resolveMemoFont(font: string, lang: string | undefined, needFaceReads: boolean): FontMemoEntry {
  const key = lang ? `${lang}\0${font}` : font;
  let entry = fontMemo.get(key);
  if (entry === undefined) {
    const spec = resolveFontForWasm(font, lang);
    entry = {
      spec,
      faceReads: spec !== null && needFaceReads ? faceReadsScript(font) : false,
      spaceW: spec !== null ? normalSpaceWidthFor(font) : 0,
    };
    if (fontMemo.size > 512) fontMemo.clear();
    fontMemo.set(key, entry);
  } else if (needFaceReads && entry.spec !== null && !entry.faceReads) {
    entry.faceReads = faceReadsScript(font);
  }
  return entry;
}

function isPlainSpan(s: InlineSpan): boolean {
  return (
    s.tab === undefined && s.ref === undefined && s.footnote === undefined
    && s.chip === undefined && s.swatch === undefined && s.math === undefined && s.mathRender === undefined
    && s.ruby === undefined && s.warichu === undefined && s.kunten === undefined
    && !s.codeSpace && !s.fixedSpace && !s.smallCaps && s.script === undefined
    && s.charStyle === undefined && !s.url && s.direction === undefined
    && !s.upright && !s.inserted && !s.captionLabel && s.labelTab === undefined
    && !s.combineUpright && s.orientation === undefined
    && s.emphasisMark === undefined && s.properName === undefined
    && s.bookTitle === undefined && s.sideline === undefined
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
 * Attempts to lay out a standard rich/RTL paragraph entirely inside Rust WASM.
 * Returns `null` whenever any option, span feature, font, or script construct
 * requires the full TypeScript path.
 */
export function measureRichWasm(
  spans: readonly InlineSpan[],
  plainText: string,
  normalFont: string,
  boldFont: string,
  italicFont: string,
  boldItalicFont: string,
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
  cjkText: boolean,
  hasTabs: boolean,
): MeasuredBlock | null {
  if (cjkText || hasTabs || measuringVertically()) return null;
  const textAlign = options?.textAlign ?? 'left';
  const ragged = textAlign !== 'justify';
  const greedy = !options?.optimal || (ragged && !options.optimalRagged);
  if (!greedy && hasKpHooks()) return null;
  if (
    options?.stacks !== undefined
    || options?.spaceBreaks !== undefined
    || options?.labelColumnPx !== undefined
    || options?.repeatHyphen === true
    || options?.hyphenateCompounds === false
    || (!greedy && options?.keepBreaks?.path === 'rich')
    || (!greedy && options?.breakAfterDashes === true && (plainText.includes('\u2014') || plainText.includes('\u2013')))
  ) {
    return null;
  }

  const x = getExports();
  if (!x) return null;

  const scState = getMeasureScriptContext();
  if (scState.enabled && scState.hanMarks) return null;

  const spanCount = spans.length;
  let usedSlotMask = 1;
  for (let i = 0; i < spanCount; i++) {
    const sp = spans[i]!;
    if (!isPlainSpan(sp)) return null;
    usedSlotMask |= 1 << ((sp.bold ? 1 : 0) | (sp.italic ? 2 : 0));
  }

  const measureLang = getMeasureLanguage();
  const normalEntry = resolveMemoFont(normalFont, measureLang, scState.enabled);
  if (normalEntry.spec === null) return null;

  const resolvedFonts: (WasmFontSpec | null)[] = [normalEntry.spec, null, null, null];
  let faceReadsMask = scState.enabled && normalEntry.faceReads ? 1 : 0;
  let maxSlot = 0;
  if (usedSlotMask !== 1) {
    const fontStrings = [normalFont, boldFont, italicFont, boldItalicFont];
    for (let s = 1; s < 4; s++) {
      if ((usedSlotMask & (1 << s)) === 0) continue;
      const entry = resolveMemoFont(fontStrings[s]!, measureLang, scState.enabled);
      if (entry.spec === null) return null;
      resolvedFonts[s] = entry.spec;
      maxSlot = s;
      if (scState.enabled && entry.faceReads) faceReadsMask |= 1 << s;
    }
  }
  const fontCount = maxSlot + 1;

  // Resolve hyphenation dictionary (if active).
  const shouldHyphenate = options?.hyphenate ?? false;
  let hyDictPtr = 0;
  let hyLeftMin = 0;
  let hyRightMin = 0;
  let hyMinWordLen = 5;
  if (shouldHyphenate) {
    const hy = activeWasmHyphenDict(plainText);
    if (hy === undefined) return null;
    if (hy !== null) {
      hyDictPtr = hy.dictPtr;
      hyLeftMin = hy.leftMin;
      hyRightMin = hy.rightMin;
      hyMinWordLen = hy.minWordLength;
    }
  }

  // Resolve kashida preset (if active).
  const kashidaOpt = !ragged && options?.kashida ? options.kashida : undefined;
  let kashidaPreset = 0;
  if (kashidaOpt) {
    const p = KASHIDA_PRESET_MAP[kashidaOpt.patterns];
    if (p === undefined) return null;
    kashidaPreset = p;
  }

  const letterSpacingPx = options?.letterSpacingPx ?? 0;
  const wordSpacingPx = options?.wordSpacingPx ?? 0;
  const baseSpaceW = Math.max(0.5, normalEntry.spaceW + letterSpacingPx + wordSpacingPx);
  const normalSpaceWidth = !ragged ? baseSpaceW : 0;
  const maxStretchRatio = ragged ? 1 : options?.maxStretchRatio ?? 1.5;
  const minShrinkRatio = ragged ? 1 : options?.minShrinkRatio ?? 0.8;
  const spaceWidth = baseSpaceW;
  const runtPenalty = options?.runtPenalty ?? 0;
  const runtMinWidth = runtPenalty > 0 ? (options?.runtMinCharacters ?? 0) * spaceWidth : 0;
  const uniformFrom = uniformMeasureFrom(options?.restWidths, options?.lineIndentsPx, options?.lineInsets);
  const widthCount = uniformFrom + 1;
  const avoid = options?.avoidHyphenAtLines;
  const avoidCount = !greedy && avoid ? avoid.length : 0;
  const ladderDemerits = !greedy && options?.ladders && options.ladders.demerits > 0 ? options.ladders.demerits : 0;
  const ladderRun = ladderDemerits > 0 ? Math.min(MAX_RUN - 1, Math.max(1, Math.round(options!.ladders!.maxRun))) : 0;
  const lastWordDemerits = !greedy && options?.lastWordDemerits !== undefined && options.lastWordDemerits > 0 ? options.lastWordDemerits : 0;
  const extraHyphenPenalty = !greedy && options?.extraHyphenPenalty !== undefined && options.extraHyphenPenalty > 0 ? options.extraHyphenPenalty : 0;
  const hyphenationZone = !greedy && ragged && shouldHyphenate ? options?.hyphenationZonePx : undefined;
  const trackingPerChar = greedy || ragged ? 0 : options?.justifyTrackingPx ?? 0;
  const raggedStretch = !greedy && ragged ? raggedStretchPx(normalFont) : 0;

  // Skip font staging & Rust decoding when the exact same font stack is already loaded.
  let fontsSame = fontCount === lastStagedCount;
  if (fontsSame) {
    for (let s = 0; s < fontCount; s++) {
      if ((resolvedFonts[s] ?? resolvedFonts[0]!) !== lastStagedSpecs[s]) {
        fontsSame = false;
        break;
      }
    }
  }
  const stageFontCount = fontsSame ? 0 : fontCount;

  // Stage all buffers in ONE WASM call.
  const textLen = plainText.length;
  const stageInfoPtr = x.meas_rp_stage(stageFontCount, textLen, spanCount, widthCount, avoidCount);
  refreshViews(x);

  const u16 = cachedU16!;
  const u32 = cachedU32!;
  const f64 = cachedF64!;

  const sb = stageInfoPtr >>> 2;
  const tBase = u32[sb]! >>> 1;
  const fuBase = u32[sb + 1]! >>> 2;
  const ffBase = u32[sb + 2]! >>> 3;
  const spBase = u32[sb + 3]! >>> 2;
  const wBase = u32[sb + 4]! >>> 3;
  const iBase = u32[sb + 5]! >>> 3;
  const aBase = u32[sb + 6]! >>> 2;
  const pu = u32[sb + 7]! >>> 2;
  const pf = u32[sb + 8]! >>> 3;

  // Copy UTF-16 text while simultaneously checking for SEA word-list code points.
  let maybeWordList = false;
  for (let i = 0; i < textLen; i++) {
    const c = plainText.charCodeAt(i);
    u16[tBase + i] = c;
    if (c >= 0x0e01 && (c <= 0x17dd || (c >= 0xa9e0 && c <= 0xaa7f))) maybeWordList = true;
  }
  if (maybeWordList && hasWordListScript(plainText)) return null;

  if (stageFontCount > 0) {
    const fallbackSpec = resolvedFonts[0]!;
    for (let s = 0; s < fontCount; s++) {
      const spec = resolvedFonts[s] ?? fallbackSpec;
      stageFont(u32, f64, fuBase, ffBase, s, spec);
      lastStagedSpecs[s] = spec;
    }
    lastStagedCount = fontCount;
  }

  let cursor = 0;
  for (let i = 0; i < spanCount; i++) {
    const sp = spans[i]!;
    const len = sp.text.length;
    const slot = (sp.bold ? 1 : 0) | (sp.italic ? 2 : 0);
    const o = spBase + i * RP_SPAN_U32_STRIDE;
    u32[o] = cursor;
    u32[o + 1] = len;
    u32[o + 2] = slot | (sp.bold ? 0x100 : 0) | (sp.italic ? 0x200 : 0);
    cursor += len;
  }

  for (let l = 0; l < widthCount; l++) {
    f64[wBase + l] = lineWidthAt(maxWidthPx, options, l);
    f64[iBase + l] = lineStartAt(options, l);
  }
  if (avoidCount > 0) {
    for (let i = 0; i < avoidCount; i++) u32[aBase + i] = avoid![i]!;
  }

  const baseRtl = (options?.direction ?? getMeasureDirection()) === 'rtl';
  let flagsBits = 0;
  if (shouldHyphenate && hyDictPtr !== 0) flagsBits |= 1 << 0;
  if (ragged) flagsBits |= 1 << 1;
  if (baseRtl) flagsBits |= 1 << 2;
  if (getMeasureArabicNumbers()) flagsBits |= 1 << 3;
  if (scState.enabled) flagsBits |= 1 << 4;
  if (measureLang !== undefined) flagsBits |= 1 << 5;
  if (measureLang !== undefined) flagsBits |= 1 << 6; // ownPieces
  if (getSlashBreaks()) flagsBits |= 1 << 7;
  if (kashidaOpt !== undefined) flagsBits |= 1 << 8;
  if (options?.runtGraded === true) flagsBits |= 1 << 9;
  flagsBits |= 1 << 10; // has_uniform_from
  if (hyphenationZone !== undefined) flagsBits |= 1 << 11;
  if (greedy) flagsBits |= 1 << 12;

  u32[pu] = flagsBits;
  u32[pu + 1] = faceReadsMask;
  u32[pu + 2] = scState.script !== undefined ? SCRIPT_CODE_MAP[scState.script] : 0;
  u32[pu + 3] = hyLeftMin;
  u32[pu + 4] = hyRightMin;
  u32[pu + 5] = hyMinWordLen;
  u32[pu + 6] = kashidaPreset;
  u32[pu + 7] = kashidaOpt ? kashidaOpt.perWord : 0;
  u32[pu + 8] = uniformFrom;
  u32[pu + 9] = (options?.looseness ?? 0) >>> 0;
  u32[pu + 10] = ladderRun;
  u32[pu + 11] = widthCount;
  u32[pu + 12] = widthCount;
  u32[pu + 13] = avoidCount;

  f64[pf] = kashidaOpt ? kashidaOpt.maxLengthPx : 0;
  f64[pf + 1] = letterSpacingPx;
  f64[pf + 2] = wordSpacingPx;
  f64[pf + 3] = normalSpaceWidth;
  f64[pf + 4] = spaceWidth;
  f64[pf + 5] = maxStretchRatio;
  f64[pf + 6] = minShrinkRatio;
  f64[pf + 7] = runtPenalty;
  f64[pf + 8] = runtMinWidth;
  f64[pf + 9] = trackingPerChar;
  f64[pf + 10] = raggedStretch;
  f64[pf + 11] = hyphenationZone ?? 0;
  f64[pf + 12] = ladderDemerits;
  f64[pf + 13] = lastWordDemerits;
  f64[pf + 14] = extraHyphenPenalty;

  const lineCount = x.meas_rp_measure(stageFontCount, textLen, spanCount, hyDictPtr) >>> 0;
  if (lineCount === 0) return null;
  if (lineCount === EMPTY_PARAGRAPH_SENTINEL) return { lines: [], totalHeight: 0 };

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
  const outKashBase = ou32[infoBase + 5]! >>> 2;
  const outOrdBase = ou32[infoBase + 6]! >>> 2;
  const outBrkBase = ou32[infoBase + 7]! >>> 2;
  const brkLen = ou32[infoBase + 8]!;
  const lastLineRunt = ou32[infoBase + 9]! !== 0;

  const baseline = lineBaselineOffset(lineHeightPx, normalFont);
  const lines: VDTLine[] = new Array(lineCount);

  for (let li = 0; li < lineCount; li++) {
    const lu = linesU32Base + li * 6;
    const lf = linesF64Base + li * 5;
    const segStart = ou32[lu]!;
    const segCount = ou32[lu + 1]!;
    const ordStart = ou32[lu + 2]!;
    const ordCount = ou32[lu + 3]!;
    const lFlags = ou32[lu + 4]!;
    const kashidaTotal = ou32[lu + 5]!;

    const segments: VDTLineSegment[] = new Array(segCount);
    const hasOutSegs = (lFlags & (LINE_FLAG_HYPHENATED | LINE_FLAG_HAS_KASHIDA)) !== 0;
    let lineText = '';
    let contigStart = -1;
    let contigEnd = -1;
    let contiguous = !hasOutSegs && segCount > 0;
    for (let si = 0; si < segCount; si++) {
      const idx = segStart + si;
      const su = segsU32Base + idx * 5;
      const tStart = ou32[su]!;
      const tLen = ou32[su + 1]!;
      const kStart = ou32[su + 2]!;
      const kCount = ou32[su + 3]!;
      const sFlags = ou32[su + 4]!;
      const segW = of64[segsF64Base + idx]!;
      const inOut = (sFlags & SEG_FLAG_TEXT_IN_OUT) !== 0;
      const segText = inOut
        ? decodeU16(ou16, outTextBase + tStart, tLen)
        : plainText.slice(tStart, tStart + tLen);

      let seg: VDTLineSegment;
      if ((sFlags & SEG_FLAG_IS_SPACE) !== 0) {
        seg = { kind: 'space', text: segText, width: segW };
      } else {
        seg = {
          kind: 'text',
          text: segText,
          width: segW,
          bold: (sFlags & SEG_FLAG_BOLD) !== 0 || undefined,
          italic: (sFlags & SEG_FLAG_ITALIC) !== 0 || undefined,
        };
        const scCode = (sFlags >>> 16) & 0xff;
        if (scCode !== 0) seg.scriptContext = SCRIPT_TAG_LIST[scCode]!;
      }
      if ((sFlags & SEG_FLAG_RTL) !== 0) seg.rtl = true;
      const level = (sFlags >>> 8) & 0xff;
      if (level > 1) seg.level = level;
      if (kCount > 0) {
        if (contiguous) {
          lineText = contigStart >= 0 ? plainText.slice(contigStart, contigEnd) : '';
          contiguous = false;
        }
        const ks: number[] = new Array(kCount);
        let from = 0;
        for (let ki = 0; ki < kCount; ki++) {
          const at = ou32[outKashBase + kStart + ki]!;
          ks[ki] = at;
          lineText += segText.slice(from, at);
          from = at + 1;
        }
        lineText += segText.slice(from);
        seg.kashida = ks;
      } else if (contiguous) {
        if (inOut) {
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

    const line: VDTLine = {
      text: lineText,
      bbox: createBoundingBox(of64[lf]!, li * lineHeightPx, of64[lf + 1]!, lineHeightPx),
      baseline: li * lineHeightPx + baseline,
      hyphenated: (lFlags & LINE_FLAG_HYPHENATED) !== 0,
      segments,
      isLastLine: (lFlags & LINE_FLAG_IS_LAST) !== 0,
    };
    if ((lFlags & LINE_FLAG_HARD_HYPHEN) !== 0) line.hardHyphen = true;
    if ((lFlags & LINE_FLAG_HAS_SPACE_RATIO) !== 0) line.justifiedSpaceRatio = of64[lf + 2]!;
    if ((lFlags & LINE_FLAG_HAS_LIMIT_RATIO) !== 0) line.justifiedSpaceLimitRatio = of64[lf + 3]!;
    if ((lFlags & LINE_FLAG_HAS_LETTER_SPACING) !== 0) line.letterSpacing = of64[lf + 4]!;
    if ((lFlags & LINE_FLAG_REVERSED_ORDER) !== 0) {
      const ord: number[] = new Array(segCount);
      for (let k = 0; k < segCount; k++) ord[k] = segCount - 1 - k;
      line.order = ord;
    } else if (ordCount > 0) {
      const ord: number[] = new Array(ordCount);
      for (let k = 0; k < ordCount; k++) ord[k] = ou32[outOrdBase + ordStart + k]!;
      line.order = ord;
    }
    if ((lFlags & LINE_FLAG_HAS_KASHIDA) !== 0) line.kashida = kashidaTotal;
    lines[li] = line;
  }

  markInsetLines(lines, maxWidthPx, options);
  if (greedy) {
    return { lines, totalHeight: lineCount * lineHeightPx };
  }
  const breaks: number[] = new Array(brkLen);
  for (let i = 0; i < brkLen; i++) breaks[i] = ou32[outBrkBase + i]!;

  return {
    lines,
    totalHeight: lineCount * lineHeightPx,
    ...(lastLineRunt ? { lastLineRunt: true } : {}),
    breaks: { path: 'rich', at: breaks },
  };
}
