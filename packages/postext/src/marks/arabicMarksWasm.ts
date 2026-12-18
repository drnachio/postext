// Batch Arabic vowel-mark ink-extent and collision pass over `postext-wasm`
// (`rust/crates/measure`, #2406). Packs a whole document's marked columns into
// flat TypedArrays, computes per-line `markInk` and sweep-line collision
// candidates in ONE WASM call, and runs `profileNeedCoords` in JS only on the
// rare pairs whose ink boxes exceed `pitch + 0.5`.

import type { ContentWarning, VDTBlock, VDTDocument, VDTLine, VDTLineSegment, VDTPage } from '../vdt.js';
import { getMeasureLanguage, measureLanguageKey, onTextWidthCacheClear } from '../measure/canvas.js';
import { fontEm } from '../measure/vertical.js';
import { readyWasmInstance } from '../knuthPlass/wasm/engine.js';
import { resolveFontForWasm, type WasmFontSpec } from '../shaping/fontFileMeasure.js';
import { segmentFont } from './cjkMarks.js';
import { lineInkExtent, lineTrailingTracking } from '../paint/lineInk.js';
import { ridesWith, standsAsMade } from '../pipeline/build/passMade.js';
import { hasArabicMarks, profileNeedCoords } from './arabicMarksInk.js';

interface AmWasmExports {
  memory: WebAssembly.Memory;
  meas_clear_caches(): void;
  meas_u16_buf(len: number): number;
  meas_fonts_u32_buf(fontCount: number): number;
  meas_fonts_f64_buf(fontCount: number): number;
  meas_am_lines_u32_buf(lineCount: number): number;
  meas_am_lines_f64_buf(lineCount: number): number;
  meas_am_segs_u32_buf(segCount: number): number;
  meas_am_segs_f64_buf(segCount: number): number;
  meas_am_process(fontCount: number, textLen: number, lineCount: number, segCount: number, numCols: number): number;
  meas_am_mark_ink_ptr(): number;
  meas_am_cand_count(): number;
  meas_am_cand_u32_ptr(): number;
  meas_am_cand_f64_ptr(): number;
}

const FONT_U32_STRIDE = 14;
const AM_LINE_U32_STRIDE = 6;
const AM_LINE_F64_STRIDE = 5;
const AM_SEG_U32_STRIDE = 5;
const AM_SEG_F64_STRIDE = 2;
const COL_KEY_SHIFT = 65536;
const TOUCH_PX = 0.5;
const round = (v: number): number => Math.round(v * 1000) / 1000;

let cacheHookInstalled = false;
function getAmExports(): AmWasmExports | null {
  const inst = readyWasmInstance();
  if (!inst) return null;
  const exp = inst.exports as Partial<AmWasmExports>;
  if (typeof exp.meas_am_process !== 'function') return null;
  if (!cacheHookInstalled) {
    cacheHookInstalled = true;
    onTextWidthCacheClear(() => {
      const i = readyWasmInstance();
      const fn = (i?.exports as Partial<AmWasmExports> | undefined)?.meas_clear_caches;
      if (typeof fn === 'function') fn();
    });
  }
  return exp as AmWasmExports;
}

let heapBuf: ArrayBuffer | null = null;
let heapU16!: Uint16Array;
let heapU32!: Uint32Array;
let heapF64!: Float64Array;

function syncViews(exp: AmWasmExports): void {
  const buf = exp.memory.buffer;
  if (buf === heapBuf) return;
  heapBuf = buf;
  heapU16 = new Uint16Array(buf);
  heapU32 = new Uint32Array(buf);
  heapF64 = new Float64Array(buf);
}

function fontOfSeg(seg: VDTLineSegment, block: VDTBlock): string {
  return !seg.fontString && !seg.bold && !seg.italic ? block.fontString : segmentFont(seg, block);
}

/**
 * Runs the full `annotateArabicMarks` pass in Rust/WASM when all fonts resolve
 * via `FontFileMetrics` (`resolveFontForWasm`). Returns `null` when WASM or
 * font files are unavailable (or an unsupported character appears), so the
 * caller seamlessly falls back to the TypeScript implementation.
 */
export function annotateArabicMarksWasm(
  doc: VDTDocument,
  columnWarnings: WeakMap<VDTPage, Map<number, ContentWarning[]>>,
): ContentWarning[] | null {
  const exp = getAmExports();
  if (!exp) return null;

  const rawLang = getMeasureLanguage();
  const language = measureLanguageKey();

  const keptAnswer = (block: VDTBlock): Map<number, ContentWarning[]> | undefined => {
    if (block.pageIndex < 0 || !standsAsMade(block)) return undefined;
    const page = doc.pages[block.pageIndex];
    return page && standsAsMade(page) ? columnWarnings.get(page) : undefined;
  };

  // Pass A: identify marked columns and check fonts.
  const markedCols = new Set<number>();
  const keptCols = new Map<number, ContentWarning[]>();
  const lineMarked = new WeakSet<VDTLine>();

  for (let bi = 0; bi < doc.blocks.length; bi++) {
    const block = doc.blocks[bi]!;
    if (block.type === 'resource' || block.designOverlay || block.hidden || !block.lines) continue;
    const ans = keptAnswer(block);
    if (ans) {
      if (block.pageIndex >= 0) {
        const key = block.pageIndex * COL_KEY_SHIFT + block.columnIndex;
        const kept = ans.get(block.columnIndex);
        if (kept && !keptCols.has(key)) keptCols.set(key, kept);
      }
      continue;
    }
    for (let li = 0; li < block.lines.length; li++) {
      const line = block.lines[li]!;
      if (hasArabicMarks(line.text)) {
        lineMarked.add(line);
        if (block.pageIndex >= 0) markedCols.add(block.pageIndex * COL_KEY_SHIFT + block.columnIndex);
      }
    }
  }

  // Assign dense column ids `0..numCols` for non-kept marked columns.
  const colKeyToId = new Map<number, number>();
  const colKeys: number[] = [];
  for (const key of markedCols) {
    if (keptCols.has(key)) continue;
    colKeyToId.set(key, colKeys.length);
    colKeys.push(key);
  }
  const numCols = colKeys.length;

  // Resolve fonts and count lines, segments, and UTF-16 text length.
  const fontMap = new Map<string, number>();
  const fontSpecs: WasmFontSpec[] = [];
  const getFontSlot = (font: string): number => {
    const hit = fontMap.get(font);
    if (hit !== undefined) return hit;
    const spec = resolveFontForWasm(font, rawLang);
    if (!spec) return -1;
    const slot = fontSpecs.length;
    fontSpecs.push(spec);
    fontMap.set(font, slot);
    return slot;
  };

  interface StagedLineRef {
    line: VDTLine;
    block: VDTBlock;
    colId: number;
    hasMarks: boolean;
    blockFontSlot: number;
  }
  const stagedLines: StagedLineRef[] = [];
  let totalSegs = 0;
  let totalU16 = 0;

  for (let bi = 0; bi < doc.blocks.length; bi++) {
    const block = doc.blocks[bi]!;
    if (block.type === 'resource' || block.designOverlay || block.hidden || !block.lines) continue;
    if (keptAnswer(block)) continue;
    const colKey = block.pageIndex >= 0 ? block.pageIndex * COL_KEY_SHIFT + block.columnIndex : -1;
    const colId = colKey >= 0 ? (colKeyToId.get(colKey) ?? -1) : -1;
    let blockFontSlot = -2;
    for (let li = 0; li < block.lines.length; li++) {
      const line = block.lines[li]!;
      const hasMarks = lineMarked.has(line);
      if (!hasMarks && colId < 0) continue;
      if (blockFontSlot === -2) {
        blockFontSlot = getFontSlot(block.fontString);
        if (blockFontSlot < 0) return null;
      }
      stagedLines.push({ line, block, colId, hasMarks, blockFontSlot });
      const segs = line.segments;
      if (!segs || segs.length === 0) {
        totalSegs += 1;
        totalU16 += line.text.length;
      } else {
        totalSegs += segs.length;
        for (let si = 0; si < segs.length; si++) {
          const seg = segs[si]!;
          if (seg.kind === 'text') {
            if ((seg.fontString || seg.bold || seg.italic) && getFontSlot(fontOfSeg(seg, block)) < 0) return null;
            totalU16 += seg.text.length;
          }
        }
      }
    }
  }

  const lineCount = stagedLines.length;
  if (lineCount === 0 && keptCols.size === 0) return [];

  // Stage into WASM flat buffers.
  const fontCount = fontSpecs.length;
  const fU32Ptr = exp.meas_fonts_u32_buf(fontCount);
  const fF64Ptr = exp.meas_fonts_f64_buf(fontCount);
  const textPtr = exp.meas_u16_buf(totalU16);
  const lU32Ptr = exp.meas_am_lines_u32_buf(lineCount);
  const lF64Ptr = exp.meas_am_lines_f64_buf(lineCount);
  const sU32Ptr = exp.meas_am_segs_u32_buf(totalSegs);
  const sF64Ptr = exp.meas_am_segs_f64_buf(totalSegs);
  syncViews(exp);

  // Write fonts.
  const fU32Off = fU32Ptr >>> 2;
  const fF64Off = fF64Ptr >>> 3;
  for (let i = 0; i < fontCount; i++) {
    const spec = fontSpecs[i]!;
    const base = fU32Off + i * FONT_U32_STRIDE;
    heapU32[base] = spec.faces.length;
    heapU32[base + 1] = spec.langId;
    for (let k = 0; k < spec.faces.length; k++) {
      const f = spec.faces[k]!;
      const fo = base + 2 + k * 3;
      heapU32[fo] = f.fontId;
      heapU32[fo + 1] = f.upem;
      heapU32[fo + 2] = f.featId;
    }
    heapF64[fF64Off + i] = spec.px;
  }

  // Write lines, segments (in visual flow order), and UTF-16 text.
  const textOff = textPtr >>> 1;
  const lU32Off = lU32Ptr >>> 2;
  const lF64Off = lF64Ptr >>> 3;
  const sU32Off = sU32Ptr >>> 2;
  const sF64Off = sF64Ptr >>> 3;
  let segCursor = 0;
  let textCursor = 0;

  for (let li = 0; li < lineCount; li++) {
    const ref = stagedLines[li]!;
    const { line, block, colId, hasMarks } = ref;
    const alignStr = block.textAlign;
    let alignCode = 0;
    let startX = line.bbox.x;
    if (alignStr === 'justify') {
      alignCode = 1;
    } else if (alignStr === 'center' || alignStr === 'right') {
      alignCode = 2;
      const lineIndent = line.bbox.x - block.bbox.x;
      const effectiveW = block.bbox.width - lineIndent;
      const tracking = (block.letterSpacing ?? 0) + (line.letterSpacing ?? 0);
      const trailing = lineTrailingTracking(line, tracking);
      const slack = Math.max(0, effectiveW - (lineInkExtent(line, 0).width - trailing));
      startX += alignStr === 'center' ? slack / 2 : slack;
    }

    const segs = line.segments;
    const segStart = segCursor;
    let segCount = 0;
    if (!segs || segs.length === 0) {
      const txt = line.text;
      const tStart = textCursor;
      const tLen = txt.length;
      for (let c = 0; c < tLen; c++) heapU16[textOff + textCursor++] = txt.charCodeAt(c);
      const su = sU32Off + segCursor * AM_SEG_U32_STRIDE;
      const sf = sF64Off + segCursor * AM_SEG_F64_STRIDE;
      heapU32[su] = tStart;
      heapU32[su + 1] = tLen;
      heapU32[su + 2] = fontMap.get(block.fontString)!;
      heapU32[su + 3] = 1; // isText
      heapU32[su + 4] = 0xffffffff;
      heapF64[sf] = line.bbox.width;
      heapF64[sf + 1] = 0;
      segCursor++;
      segCount = 1;
    } else {
      const len = segs.length;
      const order = line.order;
      const hasOrder = order !== undefined && order.length === len;
      const defFont = ref.blockFontSlot;
      for (let k = 0; k < len; k++) {
        const origIdx = hasOrder ? order[k]! : k;
        const seg = segs[origIdx]!;
        let tStart = textCursor;
        let tLen = 0;
        let fSlot = defFont;
        let sFlags = 0;
        if (seg.kind === 'text') {
          sFlags |= 1;
          const txt = seg.text;
          tLen = txt.length;
          for (let c = 0; c < tLen; c++) heapU16[textOff + textCursor++] = txt.charCodeAt(c);
          if (seg.fontString || seg.bold || seg.italic) fSlot = fontMap.get(fontOfSeg(seg, block))!;
        } else if (seg.kind === 'space') {
          sFlags |= 2;
          tStart = 0;
        }
        if (seg.hangs) sFlags |= 4;
        if (seg.autospace) sFlags |= 8;
        const su = sU32Off + segCursor * AM_SEG_U32_STRIDE;
        const sf = sF64Off + segCursor * AM_SEG_F64_STRIDE;
        heapU32[su] = tStart;
        heapU32[su + 1] = tLen;
        heapU32[su + 2] = fSlot;
        heapU32[su + 3] = sFlags;
        heapU32[su + 4] = origIdx;
        heapF64[sf] = seg.width;
        heapF64[sf + 1] = seg.baselineShift ?? 0;
        segCursor++;
      }
      segCount = len;
    }

    const flags =
      (line.isLastLine ? 1 : 0)
      | (line.ragged ? 2 : 0)
      | (line.tabbed ? 4 : 0)
      | (hasMarks ? 8 : 0);
    const lu = lU32Off + li * AM_LINE_U32_STRIDE;
    const lf = lF64Off + li * AM_LINE_F64_STRIDE;
    heapU32[lu] = colId < 0 ? 0xffffffff : colId;
    heapU32[lu + 1] = alignCode;
    heapU32[lu + 2] = flags;
    heapU32[lu + 3] = segStart;
    heapU32[lu + 4] = segCount;
    heapU32[lu + 5] = 0;
    heapF64[lf] = line.baseline;
    heapF64[lf + 1] = line.bbox.x;
    heapF64[lf + 2] = block.bbox.x;
    heapF64[lf + 3] = block.bbox.width;
    heapF64[lf + 4] = startX;
  }

  const ok = exp.meas_am_process(fontCount, textCursor, lineCount, segCursor, numCols);
  if (ok === 0) return null;

  syncViews(exp);
  const inkOff = exp.meas_am_mark_ink_ptr() >>> 3;
  for (let li = 0; li < lineCount; li++) {
    const ref = stagedLines[li]!;
    if (!ref.hasMarks || standsAsMade(ref.line)) continue;
    const above = heapF64[inkOff + li * 2]!;
    const below = heapF64[inkOff + li * 2 + 1]!;
    if (above > 0 || below > 0) ref.line.markInk = { above, below };
  }

  // Group candidate collisions by `(colId, lowerLine)` to compute max `need`.
  const candCount = exp.meas_am_cand_count();
  const warnings: ContentWarning[] = [];
  const colWarningsOut = new Map<number, ContentWarning[]>();

  if (candCount > 0) {
    const cuOff = exp.meas_am_cand_u32_ptr() >>> 2;
    const cfOff = exp.meas_am_cand_f64_ptr() >>> 3;
    const reported = new Set<VDTBlock>();

    let idx = 0;
    while (idx < candCount) {
      const upperLi = heapU32[cuOff + idx * 4]!;
      const lowerLi = heapU32[cuOff + idx * 4 + 1]!;
      const upperRef = stagedLines[upperLi]!;
      const lowerRef = stagedLines[lowerLi]!;
      const pitch = lowerRef.line.baseline - upperRef.line.baseline;
      const threshold = pitch + TOUCH_PX;
      let maxNeed = 0;
      let j = idx;
      while (j < candCount && heapU32[cuOff + j * 4] === upperLi && heapU32[cuOff + j * 4 + 1] === lowerLi) {
        if (!reported.has(lowerRef.block)) {
          const uOrig = heapU32[cuOff + j * 4 + 2]!;
          const lOrig = heapU32[cuOff + j * 4 + 3]!;
          const ux0 = heapF64[cfOff + j * 5]!;
          const ux1 = heapF64[cfOff + j * 5 + 1]!;
          const lx0 = heapF64[cfOff + j * 5 + 2]!;
          const lx1 = heapF64[cfOff + j * 5 + 3]!;
          const boxes = heapF64[cfOff + j * 5 + 4]!;
          const uSeg = uOrig === 0xffffffff ? undefined : upperRef.line.segments?.[uOrig];
          const lSeg = lOrig === 0xffffffff ? undefined : lowerRef.line.segments?.[lOrig];
          const uText = uSeg ? uSeg.text : upperRef.line.text;
          const lText = lSeg ? lSeg.text : lowerRef.line.text;
          const uFont = uSeg ? fontOfSeg(uSeg, upperRef.block) : upperRef.block.fontString;
          const lFont = lSeg ? fontOfSeg(lSeg, lowerRef.block) : lowerRef.block.fontString;
          const uShift = uSeg?.baselineShift ?? 0;
          const lShift = lSeg?.baselineShift ?? 0;
          const prof = profileNeedCoords(lx0, lx1, lText, lFont, lShift, ux0, ux1, uText, uFont, uShift, language);
          const v = prof ?? boxes;
          if (v > maxNeed) maxNeed = v;
        }
        j++;
      }
      if (!reported.has(lowerRef.block) && maxNeed > threshold) {
        reported.add(lowerRef.block);
        const block = lowerRef.block;
        const em = fontEm(block.fontString);
        const sourceStart = block.sourceStart ?? block.lines[0]?.sourceStart;
        const w: ContentWarning = {
          kind: 'arabicMarksExceedLeading',
          text: lowerRef.line.text,
          lineHeightEm: round(pitch / em),
          neededEm: round(maxNeed / em),
          ...(sourceStart !== undefined ? { sourceStart } : {}),
          ...(block.sourceEnd !== undefined ? { sourceEnd: block.sourceEnd } : {}),
          pageIndex: block.pageIndex,
        };
        const colKey = colKeys[lowerRef.colId]!;
        let list = colWarningsOut.get(colKey);
        if (!list) colWarningsOut.set(colKey, (list = []));
        list.push(w);
      }
      idx = j;
    }
  }

  // Emit warnings in document column encounter order + cache per-page column answers.
  const emittedCols = new Set<number>();
  for (let bi = 0; bi < doc.blocks.length; bi++) {
    const block = doc.blocks[bi]!;
    if (block.type === 'resource' || block.designOverlay || block.hidden || !block.lines || block.pageIndex < 0) continue;
    const key = block.pageIndex * COL_KEY_SHIFT + block.columnIndex;
    if (emittedCols.has(key)) continue;
    const kept = keptCols.get(key);
    if (kept) {
      emittedCols.add(key);
      warnings.push(...kept);
      continue;
    }
    if (!markedCols.has(key)) continue;
    emittedCols.add(key);
    const given = colWarningsOut.get(key) ?? [];
    warnings.push(...given);
    const page = doc.pages[block.pageIndex];
    if (page) {
      let answer = columnWarnings.get(page);
      if (!answer) columnWarnings.set(page, (answer = new Map()));
      answer.set(block.columnIndex, given);
      ridesWith(page, given);
    }
  }

  return warnings;
}
