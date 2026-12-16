// Pure nine-slice geometry compiler for decorative bitmaps (`fit: 'slice'`, #2310).
// Compiles a destination box, natural image dimensions and physical cap insets
// into normalized `(src, dst)` patches shared identically by Canvas, HTML/EPUB
// and PDF backends.

import { createBoundingBox, type BoundingBox, type VDTImageSlicePatch } from '../vdt.js';

export interface NineSliceInsetsPx {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

export interface NineSliceInput {
  /** Destination rectangle in page px (or upright-frame px when upright). */
  box: { x: number; y: number; width: number; height: number };
  /** Natural image dimensions in px at the layout DPI (after any manual crop). */
  naturalWidth: number;
  naturalHeight: number;
  /** Physical cap insets in px at the layout DPI. */
  insets: NineSliceInsetsPx;
  /** How the four edges fill stretched spans (`'stretch'` default or `'repeat'`). */
  edges?: 'stretch' | 'repeat';
  /** How the center region fills (`'stretch'` default, `'repeat'`, or `'none'`). */
  center?: 'stretch' | 'repeat' | 'none';
  /** Optional normalized `0..1` base crop (from `Resource.crop` / `DesignImageElement.crop`). */
  baseCrop?: { x: number; y: number; width: number; height: number };
}

export interface NineSliceClamped {
  axis: 'x' | 'y' | 'both';
  insetsPx: number;
  availablePx: number;
}

export interface NineSliceResult {
  patches: VDTImageSlicePatch[];
  clamped?: NineSliceClamped;
}

const EPS = 1e-6;
const MAX_TILES_PER_AXIS = 200;

function cleanInset(v: number): number {
  return Number.isFinite(v) && v > 0 ? v : 0;
}

/** Compile nine-slice `(src, dst)` patches from a box, natural dimensions and
 *  physical cap insets (#2310). Pure. */
export function computeNineSlice(input: NineSliceInput): NineSliceResult {
  const { box, naturalWidth: natW, naturalHeight: natH } = input;
  if (box.width <= EPS || box.height <= EPS || natW <= EPS || natH <= EPS) {
    return { patches: [] };
  }
  const inL = cleanInset(input.insets.left);
  const inR = cleanInset(input.insets.right);
  const inT = cleanInset(input.insets.top);
  const inB = cleanInset(input.insets.bottom);

  let clampedX = false;
  let clampedY = false;
  let clampedInX = 0;
  let availX = box.width;
  let clampedInY = 0;
  let availY = box.height;

  // Source clamp: opposing insets cannot exceed the image's natural extent.
  let srcL = inL;
  let srcR = inR;
  if (inL + inR > natW + EPS) {
    const k = natW / (inL + inR);
    srcL = inL * k;
    srcR = inR * k;
    clampedX = true;
    clampedInX = inL + inR;
    availX = natW;
  }
  let srcT = inT;
  let srcB = inB;
  if (inT + inB > natH + EPS) {
    const k = natH / (inT + inB);
    srcT = inT * k;
    srcB = inB * k;
    clampedY = true;
    clampedInY = inT + inB;
    availY = natH;
  }

  // Destination clamp: opposing insets cannot exceed the resolved box size.
  let dstL = srcL;
  let dstR = srcR;
  if (dstL + dstR > box.width + EPS) {
    const k = box.width / (dstL + dstR);
    dstL *= k;
    dstR *= k;
    clampedX = true;
    clampedInX = inL + inR;
    availX = Math.min(availX, box.width);
  }
  let dstT = srcT;
  let dstB = srcB;
  if (dstT + dstB > box.height + EPS) {
    const k = box.height / (dstT + dstB);
    dstT *= k;
    dstB *= k;
    clampedY = true;
    clampedInY = inT + inB;
    availY = Math.min(availY, box.height);
  }

  const baseX = input.baseCrop?.x ?? 0;
  const baseY = input.baseCrop?.y ?? 0;
  const baseW = input.baseCrop?.width ?? 1;
  const baseH = input.baseCrop?.height ?? 1;
  const mapU = (u: number) => baseX + u * baseW;
  const mapV = (v: number) => baseY + v * baseH;

  const u0 = 0;
  const u1 = srcL / natW;
  const u2 = (natW - srcR) / natW;
  const u3 = 1;

  const v0 = 0;
  const v1 = srcT / natH;
  const v2 = (natH - srcB) / natH;
  const v3 = 1;

  const dx0 = box.x;
  const dx1 = box.x + dstL;
  const dx2 = box.x + box.width - dstR;
  const dx3 = box.x + box.width;

  const dy0 = box.y;
  const dy1 = box.y + dstT;
  const dy2 = box.y + box.height - dstB;
  const dy3 = box.y + box.height;

  const cols: readonly [number, number, number, number][] = [
    [u0, u1, dx0, dx1],
    [u1, u2, dx1, dx2],
    [u2, u3, dx2, dx3],
  ];
  const rows: readonly [number, number, number, number][] = [
    [v0, v1, dy0, dy1],
    [v1, v2, dy1, dy2],
    [v2, v3, dy2, dy3],
  ];

  const edgesMode = input.edges ?? 'stretch';
  const centerMode = input.center ?? 'stretch';
  const natCenterW = Math.max(0, natW - srcL - srcR);
  const natCenterH = Math.max(0, natH - srcT - srcB);

  const axisTiles = (
    dStart: number,
    dEnd: number,
    sStart: number,
    sEnd: number,
    tileNaturalPx: number,
    repeat: boolean,
  ): Array<[number, number, number, number]> => {
    const dSpan = dEnd - dStart;
    const sSpan = sEnd - sStart;
    if (dSpan <= EPS || sSpan <= EPS) return [];
    if (!repeat || tileNaturalPx <= EPS) return [[dStart, dSpan, sStart, sSpan]];
    const step = Math.max(tileNaturalPx, dSpan / MAX_TILES_PER_AXIS);
    const out: Array<[number, number, number, number]> = [];
    let pos = dStart;
    while (pos < dEnd - EPS) {
      const rem = dEnd - pos;
      const take = Math.min(step, rem);
      const frac = take / step;
      out.push([pos, take, sStart, sSpan * frac]);
      pos += take;
    }
    return out;
  };

  const patches: VDTImageSlicePatch[] = [];
  for (let r = 0; r < 3; r++) {
    const [sv0, sv1, ry0, ry1] = rows[r]!;
    for (let c = 0; c < 3; c++) {
      if (r === 1 && c === 1 && centerMode === 'none') continue;
      const [su0, su1, cx0, cx1] = cols[c]!;
      const isCenter = r === 1 && c === 1;
      const repeatX = c === 1 && (isCenter ? centerMode === 'repeat' : edgesMode === 'repeat');
      const repeatY = r === 1 && (isCenter ? centerMode === 'repeat' : edgesMode === 'repeat');
      const xList = axisTiles(cx0, cx1, su0, su1, natCenterW, repeatX);
      const yList = axisTiles(ry0, ry1, sv0, sv1, natCenterH, repeatY);
      for (const [py, ph, tv, th] of yList) {
        for (const [px, pw, tu, tw] of xList) {
          patches.push({
            src: { x: mapU(tu), y: mapV(tv), width: tw * baseW, height: th * baseH },
            dst: createBoundingBox(px, py, pw, ph),
          });
        }
      }
    }
  }

  let clamped: NineSliceClamped | undefined;
  if (clampedX && clampedY) {
    const overX = clampedInX - availX;
    const overY = clampedInY - availY;
    clamped = {
      axis: 'both',
      insetsPx: overX >= overY ? clampedInX : clampedInY,
      availablePx: overX >= overY ? availX : availY,
    };
  } else if (clampedX) {
    clamped = { axis: 'x', insetsPx: clampedInX, availablePx: availX };
  } else if (clampedY) {
    clamped = { axis: 'y', insetsPx: clampedInY, availablePx: availY };
  }

  return { patches, ...(clamped ? { clamped } : {}) };
}

/** Resolve a `DesignImageSlice` (with `Dimension` insets) at `dpi` and compile
 *  its patches plus rounded mm clamp info for VDT/diagnostics (#2310). */
export function resolveImageSlice(
  box: { x: number; y: number; width: number; height: number },
  naturalWidth: number,
  naturalHeight: number,
  slice: { top: { value: number; unit: string }; right: { value: number; unit: string }; bottom: { value: number; unit: string }; left: { value: number; unit: string }; edges?: 'stretch' | 'repeat'; center?: 'stretch' | 'repeat' | 'none' },
  toPx: (d: { value: number; unit: string }) => number,
  dpi: number,
  resourceId: string,
  baseCrop?: { x: number; y: number; width: number; height: number },
): { slices: VDTImageSlicePatch[]; sliceClamped?: { axis: 'x' | 'y' | 'both'; insetsMm: number; availableMm: number; resourceId: string } } {
  const res = computeNineSlice({
    box,
    naturalWidth,
    naturalHeight,
    insets: { top: toPx(slice.top), right: toPx(slice.right), bottom: toPx(slice.bottom), left: toPx(slice.left) },
    edges: slice.edges,
    center: slice.center,
    baseCrop,
  });
  const mmPx = dpi / 25.4;
  const r1 = (v: number) => Math.round(v * 10) / 10;
  return {
    slices: res.patches,
    ...(res.clamped ? {
      sliceClamped: {
        axis: res.clamped.axis,
        insetsMm: r1(res.clamped.insetsPx / mmPx),
        availableMm: r1(res.clamped.availablePx / mmPx),
        resourceId,
      },
    } : {}),
  };
}
