/**
 * Overlay exercises on composed pages (#2291): interactive answer regions
 * bound to template frames (`at="#frame"`) or explicit page coordinates
 * (`rect="x y w h"`) without touching the composed page's print layout.
 *
 * Overlay `:::exercise{overlay}` fences are extracted before layout so they
 * emit zero print blocks (byte-identical PDF/Canvas), then resolved against
 * the committed `VDTComposedPage` frames right after placement.
 */

import type { ContentBlock, DirectiveAttrs } from '../parse/index.js';
import { parseDirectiveAttrs } from '../parse/attrs.js';
import type { ResolvedExerciseStyle, ResolvedExercisesConfig } from '../defaults/boxes/exercises.js';
import { frameContentRect, frameMatrix } from '../composed/paint.js';
import type { BoundingBox, ContentWarning, VDTComposedPage, VDTFrame, VDTPage } from '../vdt.js';
import type { ExerciseKind, ExerciseModel } from './types.js';
import type { ExerciseRecord, ExerciseSlot, OverlayRect } from './record.js';
import { plain, runOf } from './text.js';

/** Author-specified hit region for an overlay slot or bar. */
export interface OverlayRegionSpec {
  /** Frame name on the composed page (`#frame` or `frame`). */
  at?: string;
  /** Four lengths `x y w h` in `mm`, `cm`, `in`, `pt`, `px`, `em`, or `%`. */
  rect?: string;
  lines?: number;
}

/** One parsed slot of an overlay exercise before composed page layout. */
export interface RawOverlaySlot {
  slot: ExerciseSlot;
  region?: OverlayRegionSpec;
  subRegions?: Record<string, OverlayRegionSpec>;
  sourceStart: number;
  sourceEnd: number;
}

/** One parsed `:::exercise{overlay}` waiting for its composed page to lay out. */
export interface RawOverlayExercise {
  fenceIndex: number;
  id: number;
  ordinal: number;
  number: string;
  kind: ExerciseKind;
  style: string;
  sourceStart: number;
  sourceEnd: number;
  anchor?: string;
  anchorText?: string;
  title?: string;
  mark?: string;
  key: string;
  solution?: string[];
  hints?: string[];
  bar?: string;
  slots: RawOverlaySlot[];
}

/** Whether a `:::exercise` fence requests overlay mode (`overlay` or `overlay="true"`). */
export function isOverlayExercise(attrs: DirectiveAttrs | undefined): boolean {
  if (!attrs) return false;
  return attrs.overlay !== undefined && attrs.overlay !== 'false' && attrs.overlay !== '0';
}

/** Extract a trailing `{key="val" ...}` attribute blob from a block's plain text. */
function trailingAttrs(text: string): { text: string; attrs: DirectiveAttrs } {
  const m = /\s*\{([^{}]+)\}\s*$/.exec(text);
  if (!m) return { text: text.trim(), attrs: {} };
  const attrs = parseDirectiveAttrs(m[1]!);
  if (Object.keys(attrs).length === 0) return { text: text.trim(), attrs: {} };
  return { text: text.slice(0, m.index).trim(), attrs };
}

function regionFromAttrs(attrs: DirectiveAttrs | undefined): OverlayRegionSpec | undefined {
  if (!attrs) return undefined;
  const at = attrs.at?.trim();
  const rect = attrs.rect?.trim();
  const lines = attrs.lines !== undefined ? parseInt(attrs.lines, 10) : NaN;
  if (!at && !rect) return undefined;
  return {
    ...(at ? { at } : {}),
    ...(rect ? { rect } : {}),
    ...(Number.isFinite(lines) && lines > 0 ? { lines } : {}),
  };
}

/** Parse one `:::exercise{overlay}` into a {@link RawOverlayExercise} without
 *  emitting any print blocks. */
export function parseOverlayExercise(
  blocks: readonly ContentBlock[],
  ex: ExerciseModel,
  style: ResolvedExerciseStyle,
  book: ResolvedExercisesConfig,
  number: string,
  fenceIndex: number,
  newId: () => number,
): RawOverlayExercise {
  const sol = ex.solutions.flatMap((s) => {
    const out: string[] = [];
    for (let j = s.start + 1; j < s.end; j++) {
      const b = blocks[j]!;
      if (b.type === 'paragraph' || b.type === 'listItem') out.push(plain(runOf(b)));
    }
    return out;
  });
  const hints = ex.hints.flatMap((h) => {
    const out: string[] = [];
    for (let j = h.start + 1; j < h.end; j++) {
      const b = blocks[j]!;
      if (b.type === 'paragraph' || b.type === 'listItem') out.push(plain(runOf(b)));
    }
    return out;
  });

  const slots: RawOverlaySlot[] = [];
  const keyParts: string[] = [];
  const exBodyBlocks = ex.body.map((k) => blocks[k]!).filter(Boolean);

  if (ex.kind === 'choice' && ex.questions.length > 0) {
    ex.questions.forEach((q, qi) => {
      const group = `q${qi + 1}`;
      const subRegions: Record<string, OverlayRegionSpec> = {};
      const correct: number[] = [];
      const rightLabels: string[] = [];
      q.options.forEach((opt, oi) => {
        const blk = blocks[opt.block]!;
        const { text, attrs } = trailingAttrs(plain(runOf(blk)));
        const reg = regionFromAttrs(attrs);
        if (reg) subRegions[`${group}o${oi + 1}`] = reg;
        if (opt.correct) {
          correct.push(oi + 1);
          rightLabels.push(text || String.fromCharCode(97 + oi));
        }
      });
      const firstBlk = blocks[q.options[0]!.block]!;
      slots.push({
        slot: { key: group, kind: 'choice', options: q.options.length, correct, multiple: q.multiple },
        subRegions,
        sourceStart: firstBlk.sourceStart,
        sourceEnd: firstBlk.sourceEnd,
      });
      if (rightLabels.length > 0) keyParts.push(`${ex.questions.length > 1 ? `${qi + 1} ` : ''}${rightLabels.join(', ')}`);
    });
  } else if (ex.kind === 'truefalse' && ex.questions.length > 0) {
    const [tLabel, fLabel] = style.trueFalse.labels;
    ex.questions.forEach((q, qi) => {
      const opt = q.options[0]!;
      const blk = blocks[opt.block]!;
      const { attrs } = trailingAttrs(plain(runOf(blk)));
      const slotKey = `tf${qi + 1}`;
      const trueSpec = attrs.trueAt || attrs.trueRect
        ? { ...(attrs.trueAt ? { at: attrs.trueAt.trim() } : {}), ...(attrs.trueRect ? { rect: attrs.trueRect.trim() } : {}) }
        : attrs.falseAt || attrs.falseRect
          ? regionFromAttrs(attrs)
          : undefined;
      const falseSpec = attrs.falseAt || attrs.falseRect
        ? { ...(attrs.falseAt ? { at: attrs.falseAt.trim() } : {}), ...(attrs.falseRect ? { rect: attrs.falseRect.trim() } : {}) }
        : undefined;
      if (trueSpec && falseSpec) {
        slots.push({
          slot: { key: slotKey, kind: 'truefalse', correct: [opt.correct ? 1 : 2] },
          subRegions: { [`${slotKey}t`]: trueSpec, [`${slotKey}f`]: falseSpec },
          sourceStart: blk.sourceStart,
          sourceEnd: blk.sourceEnd,
        });
      } else {
        slots.push({
          slot: { key: slotKey, kind: 'truefalse', correct: [opt.correct ? 1 : 2] },
          region: regionFromAttrs(attrs),
          sourceStart: blk.sourceStart,
          sourceEnd: blk.sourceEnd,
        });
      }
      keyParts.push(`${qi + 1} ${opt.correct ? tLabel : fLabel}`);
    });
  } else if (ex.kind === 'mark') {
    let n = 0;
    for (const blk of exBodyBlocks) {
      const { attrs } = trailingAttrs(plain(runOf(blk)));
      const hasGap = blk.spans.some((s) => s.chip?.gap);
      const target = hasGap || (blk.type === 'listItem' && blk.listKind === 'task' && blk.checked === true) || attrs.correct === 'true';
      const gap = blk.spans.find((s) => s.chip?.gap)?.chip?.gap;
      const key = `w${++n}`;
      const reg = regionFromAttrs(gap?.attrs) ?? regionFromAttrs(attrs);
      slots.push({
        slot: { key, kind: 'mark', correct: target ? [1] : [] },
        region: reg,
        sourceStart: blk.sourceStart,
        sourceEnd: blk.sourceEnd,
      });
      if (target) {
        const ans = gap?.texts[0] ?? trailingAttrs(plain(runOf(blk))).text;
        if (ans) keyParts.push(ans);
      }
    }
  } else if (ex.kind === 'order') {
    exBodyBlocks.forEach((blk, idx) => {
      const { text, attrs } = trailingAttrs(plain(runOf(blk)));
      const accept = text ? [text] : [String(idx + 1)];
      const key = `o${idx + 1}`;
      slots.push({
        slot: { key, kind: 'rank', accept },
        region: regionFromAttrs(attrs),
        sourceStart: blk.sourceStart,
        sourceEnd: blk.sourceEnd,
      });
      keyParts.push(accept[0]!);
    });
  } else if (ex.kind === 'open') {
    const items = exBodyBlocks.filter((b) => b.type === 'listItem' || regionFromAttrs(trailingAttrs(plain(runOf(b))).attrs));
    if (items.length > 0) {
      items.forEach((blk, idx) => {
        const { attrs } = trailingAttrs(plain(runOf(blk)));
        const boxId = newId();
        slots.push({
          slot: { key: `t${idx + 1}`, kind: 'text', box: boxId, ...(sol[idx] ? { accept: [sol[idx]!] } : {}) },
          region: regionFromAttrs(attrs),
          sourceStart: blk.sourceStart,
          sourceEnd: blk.sourceEnd,
        });
      });
    } else {
      const boxId = newId();
      slots.push({
        slot: { key: 't1', kind: 'text', box: boxId, ...(sol[0] ? { accept: [sol[0]!] } : {}) },
        region: regionFromAttrs(ex.attrs),
        sourceStart: ex.sourceStart,
        sourceEnd: ex.sourceEnd,
      });
    }
  } else {
    // Default (`gaps` and inline blanks): each gap `[[...]]` in body blocks becomes a slot.
    let n = 0;
    for (const blk of exBodyBlocks) {
      const { text: strippedText, attrs: lineAttrs } = trailingAttrs(plain(runOf(blk)));
      const gapSpans = blk.spans.filter((s) => s.chip?.gap);
      if (gapSpans.length > 0) {
        for (const sp of gapSpans) {
          const gap = sp.chip!.gap!;
          const num = ++n;
          const slotKey = gap.attrs?.key?.trim() || (gapSpans.length === 1 && /^[A-Za-z][A-Za-z0-9_-]*\s*:/.test(strippedText)
            ? strippedText.slice(0, strippedText.indexOf(':')).trim()
            : `g${num}`);
          const reg = regionFromAttrs(gap.attrs) ?? (gapSpans.length === 1 ? regionFromAttrs(lineAttrs) : undefined);
          const accept = gap.texts.map((t) => t.trim()).filter(Boolean);
          slots.push({
            slot: { key: slotKey, kind: 'gap', accept },
            region: reg,
            sourceStart: blk.sourceStart,
            sourceEnd: blk.sourceEnd,
          });
          if (accept[0]) keyParts.push(ex.gaps.length > 1 ? `${num} ${accept[0]}` : accept[0]);
        }
      } else {
        const reg = regionFromAttrs(lineAttrs);
        if (reg) {
          const num = ++n;
          const m = /^([A-Za-z][A-Za-z0-9_-]*)\s*:\s*(.*)$/.exec(strippedText);
          const slotKey = m ? m[1]! : `g${num}`;
          const answerText = (m ? m[2]! : strippedText).trim();
          const accept = answerText ? answerText.split('|').map((s) => s.trim()).filter(Boolean) : [];
          slots.push({
            slot: { key: slotKey, kind: 'gap', ...(accept.length > 0 ? { accept } : {}) },
            region: reg,
            sourceStart: blk.sourceStart,
            sourceEnd: blk.sourceEnd,
          });
          if (accept[0]) keyParts.push(accept[0]);
        }
      }
    }
  }

  const label = style.number.label || book.words.exercise;
  const anchorText = ex.attrs.id && number ? `${label} ${number}` : undefined;
  return {
    fenceIndex,
    id: ex.id,
    ordinal: ex.ordinal,
    number,
    kind: ex.kind,
    style: style.id,
    sourceStart: ex.sourceStart,
    sourceEnd: ex.sourceEnd,
    ...(ex.attrs.id ? { anchor: ex.attrs.id } : {}),
    ...(anchorText ? { anchorText } : {}),
    ...(ex.attrs.title ? { title: ex.attrs.title } : {}),
    ...(ex.attrs.mark ? { mark: ex.attrs.mark } : {}),
    key: keyParts.join(' · '),
    ...(sol.length > 0 ? { solution: sol } : {}),
    ...(hints.length > 0 ? { hints } : {}),
    ...(ex.attrs.bar ? { bar: ex.attrs.bar.trim() } : {}),
    slots,
  };
}

/** Parse one length token (`mm`, `cm`, `in`, `pt`, `px`, `em`, `%`) into px. */
function parseLengthToken(token: string, refPx: number, dpi: number, emPx: number): number | undefined {
  const m = /^(-?\d+(?:\.\d+)?)(mm|cm|in|pt|px|em|%)?$/.exec(token.trim());
  if (!m) return undefined;
  const v = Number(m[1]);
  if (!Number.isFinite(v)) return undefined;
  switch (m[2] ?? 'px') {
    case 'mm': return (v / 25.4) * dpi;
    case 'cm': return (v / 2.54) * dpi;
    case 'in': return v * dpi;
    case 'pt': return (v / 72) * dpi;
    case 'em': return v * emPx;
    case '%': return (v / 100) * refPx;
    default: return v;
  }
}

/** Parse `x y w h` (or `x y` for a bar anchor) against `ref`. */
function parseRectSpec(spec: string, ref: BoundingBox, dpi: number, emPx: number, allowPoint = false): OverlayRect | undefined {
  const tokens = spec.trim().split(/[\s,]+/).filter(Boolean);
  if (tokens.length !== 4 && !(allowPoint && tokens.length === 2)) return undefined;
  const x = parseLengthToken(tokens[0]!, ref.width, dpi, emPx);
  const y = parseLengthToken(tokens[1]!, ref.height, dpi, emPx);
  const w = tokens.length === 4 ? parseLengthToken(tokens[2]!, ref.width, dpi, emPx) : 0;
  const h = tokens.length === 4 ? parseLengthToken(tokens[3]!, ref.height, dpi, emPx) : 0;
  if (x === undefined || y === undefined || w === undefined || h === undefined) return undefined;
  if (!allowPoint && (w <= 0 || h <= 0)) return undefined;
  return { x: ref.x + x, y: ref.y + y, width: Math.max(0, w), height: Math.max(0, h) };
}

function round1(v: number): number {
  return Math.round(v * 10) / 10;
}

/** Resolve all overlay exercises belonging to one placed composed page (or
 *  2-page spread) against its committed frames and trim boxes (#2291). */
export function resolveComposedPageOverlays(input: {
  overlays: readonly RawOverlayExercise[];
  placed: readonly { page: VDTPage; composed: VDTComposedPage }[];
  dpi: number;
  emPx: number;
  trimOffset: number;
}): { records: ExerciseRecord[]; warnings: ContentWarning[] } {
  const { overlays, placed, dpi, emPx, trimOffset } = input;
  if (overlays.length === 0 || placed.length === 0) return { records: [], warnings: [] };
  const pxPerMm = dpi / 25.4;
  const first = placed[0]!;
  const template = first.composed.template;
  const fenceIndex = first.composed.fenceIndex;

  // Map frame name -> { page, frame } across the placed sides of this page/spread.
  const framesByName = new Map<string, { page: VDTPage; frame: VDTFrame }>();
  for (const s of placed) {
    for (const f of s.composed.frames) {
      if (!f.facingBlocks && !framesByName.has(f.name)) framesByName.set(f.name, { page: s.page, frame: f });
    }
  }
  const knownFrames = [...framesByName.keys()];
  const trimOf = (page: VDTPage): BoundingBox => ({
    x: trimOffset,
    y: trimOffset,
    width: Math.max(1, page.width - 2 * trimOffset),
    height: Math.max(1, page.height - 2 * trimOffset),
  });

  const records: ExerciseRecord[] = [];
  const warnings: ContentWarning[] = [];
  // Track all resolved rects per page to detect accidental overlaps.
  const placedRectsByPage = new Map<number, Array<{ slot: string; rect: OverlayRect; sourceStart: number; sourceEnd: number }>>();

  const resolveOne = (
    spec: OverlayRegionSpec | undefined,
    slotLabel: string,
    sourceStart: number,
    sourceEnd: number,
  ): { page: VDTPage; rect: OverlayRect } | undefined => {
    if (!spec) {
      warnings.push({ kind: 'overlayRegionMissing', template, slot: slotLabel, fenceIndex, sourceStart, sourceEnd, pageIndex: first.page.index });
      return undefined;
    }
    if (spec.at) {
      const name = spec.at.replace(/^#/, '');
      const hit = framesByName.get(name);
      if (!hit) {
        warnings.push({ kind: 'overlayFrameUnknown', template, frame: name, slot: slotLabel, fenceIndex, known: knownFrames, sourceStart, sourceEnd, pageIndex: first.page.index });
        return undefined;
      }
      const base = frameContentRect(hit.frame);
      const m = frameMatrix(hit.frame);
      if (spec.rect) {
        const sub = parseRectSpec(spec.rect, base, dpi, emPx);
        if (!sub) {
          warnings.push({ kind: 'overlayRegionMissing', template, slot: slotLabel, fenceIndex, sourceStart, sourceEnd, pageIndex: hit.page.index });
          return undefined;
        }
        return { page: hit.page, rect: { ...sub, ...(m ? { matrix: m } : {}) } };
      }
      return { page: hit.page, rect: { x: base.x, y: base.y, width: base.width, height: base.height, ...(m ? { matrix: m } : {}) } };
    }
    if (spec.rect) {
      const parsed = parseRectSpec(spec.rect, trimOf(first.page), dpi, emPx);
      if (!parsed) {
        warnings.push({ kind: 'overlayRegionMissing', template, slot: slotLabel, fenceIndex, sourceStart, sourceEnd, pageIndex: first.page.index });
        return undefined;
      }
      return { page: first.page, rect: parsed };
    }
    warnings.push({ kind: 'overlayRegionMissing', template, slot: slotLabel, fenceIndex, sourceStart, sourceEnd, pageIndex: first.page.index });
    return undefined;
  };

  for (const raw of overlays) {
    const resolvedSlots: ExerciseSlot[] = [];
    let targetPage: VDTPage = first.page;
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;

    const recordRect = (page: VDTPage, slotLabel: string, rect: OverlayRect, sourceStart: number, sourceEnd: number): void => {
      targetPage = page;
      minX = Math.min(minX, rect.x);
      minY = Math.min(minY, rect.y);
      maxX = Math.max(maxX, rect.x + rect.width);
      maxY = Math.max(maxY, rect.y + rect.height);
      const trim = trimOf(page);
      const overLeft = trim.x - rect.x;
      const overTop = trim.y - rect.y;
      const overRight = (rect.x + rect.width) - (trim.x + trim.width);
      const overBottom = (rect.y + rect.height) - (trim.y + trim.height);
      const excessPx = Math.max(overLeft, overTop, overRight, overBottom);
      if (excessPx > 0.5) {
        warnings.push({
          kind: 'overlayRegionOutOfBounds',
          template,
          slot: slotLabel,
          fenceIndex,
          excessMm: round1(excessPx / pxPerMm),
          sourceStart,
          sourceEnd,
          pageIndex: page.index,
        });
      }
      const list = placedRectsByPage.get(page.index) ?? [];
      for (const prev of list) {
        const ox = Math.min(prev.rect.x + prev.rect.width, rect.x + rect.width) - Math.max(prev.rect.x, rect.x);
        const oy = Math.min(prev.rect.y + prev.rect.height, rect.y + rect.height) - Math.max(prev.rect.y, rect.y);
        if (ox > 0.5 && oy > 0.5 && ox * oy > 4) {
          warnings.push({
            kind: 'overlayRegionOverlap',
            template,
            slot: slotLabel,
            withSlot: prev.slot,
            fenceIndex,
            overlapMm2: round1((ox * oy) / (pxPerMm * pxPerMm)),
            sourceStart,
            sourceEnd,
            pageIndex: page.index,
          });
        }
      }
      list.push({ slot: slotLabel, rect, sourceStart, sourceEnd });
      placedRectsByPage.set(page.index, list);
    };

    for (const rs of raw.slots) {
      if (rs.subRegions) {
        const subResolved: Record<string, OverlayRect> = {};
        for (const [subKey, subSpec] of Object.entries(rs.subRegions)) {
          const hit = resolveOne(subSpec, subKey, rs.sourceStart, rs.sourceEnd);
          if (hit) {
            subResolved[subKey] = hit.rect;
            recordRect(hit.page, subKey, hit.rect, rs.sourceStart, rs.sourceEnd);
          }
        }
        resolvedSlots.push({ ...rs.slot, ...(Object.keys(subResolved).length > 0 ? { regions: subResolved } : {}) });
      } else {
        const hit = resolveOne(rs.region, rs.slot.key, rs.sourceStart, rs.sourceEnd);
        if (hit) {
          recordRect(hit.page, rs.slot.key, hit.rect, rs.sourceStart, rs.sourceEnd);
          const linePt = rs.slot.kind === 'text' && rs.region?.lines && rs.region.lines > 0
            ? ((hit.rect.height / rs.region.lines) * 72) / dpi
            : rs.slot.linePt;
          resolvedSlots.push({ ...rs.slot, region: hit.rect, ...(linePt !== undefined ? { linePt } : {}) });
        } else {
          resolvedSlots.push(rs.slot);
        }
      }
    }

    // Outer box / exercise bar anchor: explicit `bar` attribute or union of regions.
    let bbox: OverlayRect = Number.isFinite(minX)
      ? { x: minX, y: minY, width: Math.max(1, maxX - minX), height: Math.max(1, maxY - minY) }
      : trimOf(targetPage);
    if (raw.bar) {
      if (raw.bar.startsWith('#')) {
        const name = raw.bar.slice(1);
        const hit = framesByName.get(name);
        if (hit) {
          targetPage = hit.page;
          const b = frameContentRect(hit.frame);
          bbox = { x: b.x, y: b.y, width: b.width, height: b.height };
        } else {
          warnings.push({ kind: 'overlayFrameUnknown', template, frame: name, fenceIndex, known: knownFrames, sourceStart: raw.sourceStart, sourceEnd: raw.sourceEnd, pageIndex: targetPage.index });
        }
      } else {
        const parsed = parseRectSpec(raw.bar, trimOf(targetPage), dpi, emPx, true);
        if (parsed) bbox = parsed;
      }
    }

    records.push({
      id: raw.id,
      ordinal: raw.ordinal,
      number: raw.number,
      kind: raw.kind,
      style: raw.style,
      slots: resolvedSlots,
      key: raw.key,
      sourceStart: raw.sourceStart,
      overlay: { pageIndex: targetPage.index, bbox },
      ...(raw.solution ? { solution: raw.solution } : {}),
      ...(raw.hints ? { hints: raw.hints } : {}),
      ...(raw.anchor ? { anchor: raw.anchor } : {}),
      ...(raw.anchorText ? { anchorText: raw.anchorText } : {}),
      ...(raw.title ? { title: raw.title } : {}),
      ...(raw.mark ? { mark: raw.mark } : {}),
    });
  }

  return { records, warnings };
}
