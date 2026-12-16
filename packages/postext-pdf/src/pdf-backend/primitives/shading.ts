/**
 * Shared PDF shading builder (#2293, #2288, #2289): paints linear (Axial,
 * ShadingType 2) and radial (ShadingType 3) multi-stop gradients in RGB,
 * CMYK or Grayscale colour spaces, with deduplicated `/Shading` resources
 * and luminosity `/SMask` soft-masks when stop alpha varies.
 */

import {
  ColorTypes,
  PDFContext,
  PDFDict,
  PDFName,
  PDFOperator,
  PDFRef,
  popGraphicsState,
  pushGraphicsState,
  setGraphicsState,
  type Color,
} from 'pdf-lib';
import { gradientBoxCoords, type BoundingBox, type VDTGradient } from 'postext';
import { alphaOf, alphaStateOp, colorFromHex, ensurePageTransparencyGroup, opt } from './color.js';
import type { PageCtx } from '../primitives.js';

const shadingRefs = new WeakMap<PDFContext, Map<string, PDFRef>>();
const shadingNames = new WeakMap<object, Map<PDFRef, string>>();
const smaskStateRefs = new WeakMap<PDFContext, Map<string, PDFRef>>();
const smaskStateNames = new WeakMap<object, Map<PDFRef, string>>();

function colorChannels(color: Color): { space: 'DeviceRGB' | 'DeviceCMYK' | 'DeviceGray'; c: number[] } {
  if (color.type === ColorTypes.CMYK) return { space: 'DeviceCMYK', c: [color.cyan, color.magenta, color.yellow, color.key] };
  if (color.type === ColorTypes.Grayscale) return { space: 'DeviceGray', c: [color.gray] };
  return { space: 'DeviceRGB', c: [color.red, color.green, color.blue] };
}

/** Build a Type 2 (exponential N=1) or Type 3 (stitching) PDF function from
 *  sorted `(offset, channels)` stops. */
export function buildStitchingFunction(
  context: PDFContext,
  stops: ReadonlyArray<{ offset: number; c: number[] }>,
): PDFDict {
  const clean = stops.length === 1
    ? [{ offset: 0, c: stops[0]!.c }, { offset: 1, c: stops[0]!.c }]
    : stops;
  const fns: PDFDict[] = [];
  const bounds: number[] = [];
  const encode: number[] = [];
  // Ensure domain covers [0, 1] cleanly.
  const list: Array<{ offset: number; c: number[] }> = [];
  if (clean[0]!.offset > 0) list.push({ offset: 0, c: clean[0]!.c });
  for (const s of clean) list.push(s);
  if (list[list.length - 1]!.offset < 1) list.push({ offset: 1, c: list[list.length - 1]!.c });

  for (let i = 0; i + 1 < list.length; i++) {
    const a = list[i]!;
    const b = list[i + 1]!;
    if (b.offset <= a.offset && i + 2 < list.length) continue;
    if (fns.length > 0) bounds.push(a.offset);
    fns.push(context.obj({ FunctionType: 2, Domain: [0, 1], C0: a.c, C1: b.c, N: 1 }));
    encode.push(0, 1);
  }
  if (fns.length === 0) {
    const only = list[0]!.c;
    return context.obj({ FunctionType: 2, Domain: [0, 1], C0: only, C1: only, N: 1 });
  }
  return fns.length === 1
    ? fns[0]!
    : context.obj({ FunctionType: 3, Domain: [0, 1], Functions: fns, Bounds: bounds, Encode: encode });
}

/** Register a shading dictionary in `context` (deduplicated) and bind it to
 *  `resourcesDict` under `/Shading`, returning the `/Sh...` name. */
export function registerShading(
  context: PDFContext,
  resourcesDict: PDFDict,
  ownerKey: object,
  shadingDict: Record<string, unknown>,
): string {
  let byKey = shadingRefs.get(context);
  if (!byKey) shadingRefs.set(context, (byKey = new Map()));
  const key = JSON.stringify(shadingDict, (_k, v: unknown) => (v instanceof PDFDict ? v.toString() : v));
  let ref = byKey.get(key);
  if (!ref) byKey.set(key, (ref = context.register(context.obj(shadingDict as never))));

  let names = shadingNames.get(ownerKey);
  if (!names) shadingNames.set(ownerKey, (names = new Map()));
  let name = names.get(ref);
  if (!name) {
    let shadings = resourcesDict.lookupMaybe(PDFName.of('Shading'), PDFDict);
    if (!shadings) {
      shadings = context.obj({});
      resourcesDict.set(PDFName.of('Shading'), shadings);
    }
    let n = shadings.keys().length;
    do name = `ShG${++n}`;
    while (shadings.has(PDFName.of(name)));
    shadings.set(PDFName.of(name), ref);
    names.set(ref, name);
  }
  return name;
}

/** Build a luminosity `/SMask` ExtGState operator whose mask paints a gray
 *  shading of the gradient's stop alpha channel (`0..1`) over `bboxPt`. */
function alphaMaskStateOp(
  ctx: PageCtx,
  shadingType: 2 | 3,
  coords: number[],
  alphaStops: ReadonlyArray<{ offset: number; c: number[] }>,
  bboxPt: [number, number, number, number],
): PDFOperator {
  const context = ctx.page.doc.context;
  const alphaFn = buildStitchingFunction(context, alphaStops);
  const alphaShading = context.obj({
    ShadingType: shadingType,
    ColorSpace: PDFName.of('DeviceGray'),
    Coords: coords,
    Function: alphaFn,
    Extend: [true, true],
  });
  const alphaShadingRef = context.register(alphaShading);
  const streamBytes = new TextEncoder().encode('/ShM sh\n');
  const form = context.stream(streamBytes, {
    Type: PDFName.of('XObject'),
    Subtype: PDFName.of('Form'),
    FormType: 1,
    BBox: bboxPt,
    Group: context.obj({ Type: PDFName.of('Group'), S: PDFName.of('Transparency'), CS: PDFName.of('DeviceGray'), I: false, K: false }),
    Resources: context.obj({ Shading: context.obj({ ShM: alphaShadingRef }) }),
  });
  const formRef = context.register(form);
  const gsDict = context.obj({
    Type: PDFName.of('ExtGState'),
    SMask: context.obj({ Type: PDFName.of('Mask'), S: PDFName.of('Luminosity'), G: formRef }),
  });
  const gsKey = `sm:${shadingType}:${coords.map((v) => v.toFixed(3)).join(',')}:${alphaStops.map((s) => `${s.offset.toFixed(3)}=${s.c[0]!.toFixed(3)}`).join(',')}:${bboxPt.map((v) => v.toFixed(2)).join(',')}`;
  let byKey = smaskStateRefs.get(context);
  if (!byKey) smaskStateRefs.set(context, (byKey = new Map()));
  let ref = byKey.get(gsKey);
  if (!ref) {
    ref = context.register(gsDict);
    byKey.set(gsKey, ref);
  }

  const resources = ctx.page.node.normalizedEntries().Resources;
  let names = smaskStateNames.get(ctx.page);
  if (!names) smaskStateNames.set(ctx.page, (names = new Map()));
  let name = names.get(ref);
  if (!name) {
    let states = resources.lookupMaybe(PDFName.of('ExtGState'), PDFDict);
    if (!states) {
      states = context.obj({});
      resources.set(PDFName.of('ExtGState'), states);
    }
    let n = states.keys().length;
    do name = `GSsm${++n}`;
    while (states.has(PDFName.of(name)));
    states.set(PDFName.of(name), ref);
    names.set(ref, name);
  }
  return setGraphicsState(name);
}

/**
 * Return PDF operators that paint `grad` over `bbox` (VDT page px, y-down),
 * assuming the caller has ALREADY pushed graphics state and clipped to the
 * target box/path (`W n` or `W* n`).
 */
export function gradientShadingOps(
  ctx: PageCtx,
  grad: VDTGradient,
  bbox: BoundingBox,
): PDFOperator[] {
  if (grad.stops.length === 0 || bbox.width <= 0 || bbox.height <= 0) return [];
  const { scale, pageHeightPt: h } = ctx;
  const X = (px: number) => px * scale;
  const Y = (px: number) => h - px * scale;
  const parsed = grad.stops.map((s) => {
    const col = colorFromHex(s.color, ctx.colorSpace);
    return { offset: s.offset, ...colorChannels(col), alpha: alphaOf(col) };
  });
  const space = parsed[0]!.space;
  const context = ctx.page.doc.context;
  const fn = buildStitchingFunction(
    context,
    parsed.map((p) => ({ offset: p.offset, c: p.c })),
  );

  const c = gradientBoxCoords(grad, bbox);
  const shadingType: 2 | 3 = c.kind === 'linear' ? 2 : 3;
  const coords = c.kind === 'linear'
    ? [X(c.x0), Y(c.y0), X(c.x1), Y(c.y1)]
    : [X(c.fx), Y(c.fy), 0, X(c.cx), Y(c.cy), Math.max(0.01, c.r * scale)];

  const resources = ctx.page.node.normalizedEntries().Resources;
  const name = registerShading(context, resources, ctx.page, {
    ShadingType: shadingType,
    ColorSpace: PDFName.of(space),
    Coords: coords,
    Function: fn,
    Extend: [true, true],
  });

  const alphas = parsed.map((p) => p.alpha);
  const minA = Math.min(...alphas);
  const maxA = Math.max(...alphas);
  const ops: PDFOperator[] = [pushGraphicsState()];
  if (maxA - minA > 0.002) {
    // Varying alpha across stops: apply a DeviceGray luminosity soft-mask.
    ensurePageTransparencyGroup(ctx);
    const bboxPt: [number, number, number, number] = [
      X(bbox.x),
      Y(bbox.y + bbox.height),
      X(bbox.x + bbox.width),
      Y(bbox.y),
    ];
    ops.push(alphaMaskStateOp(ctx, shadingType, coords, parsed.map((p) => ({ offset: p.offset, c: [p.alpha] })), bboxPt));
  } else if (minA < 1) {
    ops.push(...opt(alphaStateOp(ctx, minA)));
  }
  ops.push(PDFOperator.of('sh' as never, [PDFName.of(name)]), popGraphicsState());
  return ops;
}

/** Build an `/SMask` ExtGState operator that masks an element with a soft
 *  linear or radial gradient (`VDTDesignCompositing.maskGradient`, #2288).
 *  Uses each stop's alpha channel (`0..1`), matching CSS `mask-image` and
 *  Canvas 2D `destination-in` semantics. */
export function maskGradientStateOp(
  ctx: PageCtx,
  grad: VDTGradient,
  bbox: BoundingBox,
): PDFOperator | null {
  if (grad.stops.length === 0 || bbox.width <= 0 || bbox.height <= 0) return null;
  ensurePageTransparencyGroup(ctx);
  const { scale, pageHeightPt: h } = ctx;
  const X = (px: number) => px * scale;
  const Y = (px: number) => h - px * scale;
  const c = gradientBoxCoords(grad, bbox);
  const shadingType: 2 | 3 = c.kind === 'linear' ? 2 : 3;
  const coords = c.kind === 'linear'
    ? [X(c.x0), Y(c.y0), X(c.x1), Y(c.y1)]
    : [X(c.fx), Y(c.fy), 0, X(c.cx), Y(c.cy), Math.max(0.01, c.r * scale)];
  const alphaStops = grad.stops.map((s) => {
    const col = colorFromHex(s.color, 'rgb');
    return { offset: s.offset, c: [alphaOf(col)] };
  });
  const bboxPt: [number, number, number, number] = [
    X(bbox.x),
    Y(bbox.y + bbox.height),
    X(bbox.x + bbox.width),
    Y(bbox.y),
  ];
  return alphaMaskStateOp(ctx, shadingType, coords, alphaStops, bboxPt);
}
