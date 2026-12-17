// Bake a 2-D affine matrix into an SVG path `d` string.
//
// Supports all SVG path commands. Relative commands are converted to absolute
// on the fly so the transform can be applied without tracking cursor state
// separately for each backend.
//
// Matrix form: [a, b, c, d, e, f] corresponds to
//   x' = a*x + c*y + e
//   y' = b*x + d*y + f

export type AffineMatrix = readonly [number, number, number, number, number, number];

export const IDENTITY: AffineMatrix = [1, 0, 0, 1, 0, 0];

export function multiply(a: AffineMatrix, b: AffineMatrix): AffineMatrix {
  return [
    a[0] * b[0] + a[2] * b[1],
    a[1] * b[0] + a[3] * b[1],
    a[0] * b[2] + a[2] * b[3],
    a[1] * b[2] + a[3] * b[3],
    a[0] * b[4] + a[2] * b[5] + a[4],
    a[1] * b[4] + a[3] * b[5] + a[5],
  ];
}

export function translate(x: number, y: number): AffineMatrix {
  return [1, 0, 0, 1, x, y];
}

export function scale(sx: number, sy: number): AffineMatrix {
  return [sx, 0, 0, sy, 0, 0];
}

type Cmd = { op: string; args: number[] };

const OP_M = 0;
const OP_L = 1;
const OP_Q = 2;
const OP_C = 3;
const OP_A = 4;
const OP_Z = 5;

/** Pre-normalized path commands in absolute coordinates (all relative commands,
 *  H/V, and S/T reflections expanded once when cached), stored in flat typed
 *  arrays so repeated glyph transforms do zero parsing or intermediate array
 *  allocations. */
interface CompiledPath {
  ops: Uint8Array;
  coords: Float64Array;
}

const PATH_TOKEN_RE = /([MmLlHhVvCcSsQqTtAaZz])|(-?\d*\.?\d+(?:[eE][-+]?\d+)?)/g;

/** The commands of the paths read last (#1632): a formula draws the same
 *  glyph outlines again and again, each at a place of its own, and reading
 *  the numbers of each was a twentieth of a maths chapter's first layout.
 *  The compiled arrays are read only, never written. */
const compiled = new Map<string, CompiledPath>();
const MAX_COMPILED = 4000;

function readCommands(d: string): Cmd[] {
  const cmds: Cmd[] = [];
  PATH_TOKEN_RE.lastIndex = 0;
  let current: Cmd | null = null;
  let m: RegExpExecArray | null;
  while ((m = PATH_TOKEN_RE.exec(d)) !== null) {
    if (m[1]) {
      current = { op: m[1], args: [] };
      cmds.push(current);
    } else if (m[2]) {
      if (!current) throw new Error('SVG path starts with a number');
      current.args.push(Number(m[2]));
    }
  }
  return cmds;
}

function compilePath(d: string): CompiledPath {
  const known = compiled.get(d);
  if (known) return known;
  const cmds = readCommands(d);
  const opsList: number[] = [];
  const coordsList: number[] = [];

  let cx = 0;
  let cy = 0;
  let startX = 0;
  let startY = 0;
  // Previous quadratic control point in ORIGINAL space, for T reflection.
  let prevQCx: number | null = null;
  let prevQCy: number | null = null;
  // Previous cubic second-control point in ORIGINAL space, for S reflection.
  let prevCC2x: number | null = null;
  let prevCC2y: number | null = null;

  const clearControlMemory = () => {
    prevQCx = prevQCy = prevCC2x = prevCC2y = null;
  };

  for (const { op, args } of cmds) {
    switch (op) {
      case 'M':
      case 'L': {
        for (let i = 0; i < args.length; i += 2) {
          const ax = args[i]!;
          const ay = args[i + 1]!;
          if (i === 0 && op === 'M') {
            opsList.push(OP_M);
            startX = ax;
            startY = ay;
          } else {
            opsList.push(OP_L);
          }
          coordsList.push(ax, ay);
          cx = ax;
          cy = ay;
        }
        clearControlMemory();
        break;
      }
      case 'm':
      case 'l': {
        for (let i = 0; i < args.length; i += 2) {
          const ax = cx + args[i]!;
          const ay = cy + args[i + 1]!;
          if (i === 0 && op === 'm') {
            opsList.push(OP_M);
            startX = ax;
            startY = ay;
          } else {
            opsList.push(OP_L);
          }
          coordsList.push(ax, ay);
          cx = ax;
          cy = ay;
        }
        clearControlMemory();
        break;
      }
      case 'H': {
        for (const a of args) {
          opsList.push(OP_L);
          coordsList.push(a, cy);
          cx = a;
        }
        clearControlMemory();
        break;
      }
      case 'h': {
        for (const a of args) {
          cx += a;
          opsList.push(OP_L);
          coordsList.push(cx, cy);
        }
        clearControlMemory();
        break;
      }
      case 'V': {
        for (const a of args) {
          opsList.push(OP_L);
          coordsList.push(cx, a);
          cy = a;
        }
        clearControlMemory();
        break;
      }
      case 'v': {
        for (const a of args) {
          cy += a;
          opsList.push(OP_L);
          coordsList.push(cx, cy);
        }
        clearControlMemory();
        break;
      }
      case 'C':
      case 'c': {
        const rel = op === 'c';
        for (let i = 0; i < args.length; i += 6) {
          const p1x = rel ? cx + args[i]! : args[i]!;
          const p1y = rel ? cy + args[i + 1]! : args[i + 1]!;
          const p2x = rel ? cx + args[i + 2]! : args[i + 2]!;
          const p2y = rel ? cy + args[i + 3]! : args[i + 3]!;
          const ex = rel ? cx + args[i + 4]! : args[i + 4]!;
          const ey = rel ? cy + args[i + 5]! : args[i + 5]!;
          opsList.push(OP_C);
          coordsList.push(p1x, p1y, p2x, p2y, ex, ey);
          prevCC2x = p2x;
          prevCC2y = p2y;
          prevQCx = prevQCy = null;
          cx = ex;
          cy = ey;
        }
        break;
      }
      case 'S':
      case 's': {
        // Expand S to C with an explicit first control point (reflection of
        // the previous cubic's second control across the current point).
        const rel = op === 's';
        for (let i = 0; i < args.length; i += 4) {
          const p1x: number = prevCC2x === null ? cx : 2 * cx - prevCC2x;
          const p1y: number = prevCC2y === null ? cy : 2 * cy - prevCC2y;
          const p2x = rel ? cx + args[i]! : args[i]!;
          const p2y = rel ? cy + args[i + 1]! : args[i + 1]!;
          const ex = rel ? cx + args[i + 2]! : args[i + 2]!;
          const ey = rel ? cy + args[i + 3]! : args[i + 3]!;
          opsList.push(OP_C);
          coordsList.push(p1x, p1y, p2x, p2y, ex, ey);
          prevCC2x = p2x;
          prevCC2y = p2y;
          prevQCx = prevQCy = null;
          cx = ex;
          cy = ey;
        }
        break;
      }
      case 'Q':
      case 'q': {
        const rel = op === 'q';
        for (let i = 0; i < args.length; i += 4) {
          const p1x = rel ? cx + args[i]! : args[i]!;
          const p1y = rel ? cy + args[i + 1]! : args[i + 1]!;
          const ex = rel ? cx + args[i + 2]! : args[i + 2]!;
          const ey = rel ? cy + args[i + 3]! : args[i + 3]!;
          opsList.push(OP_Q);
          coordsList.push(p1x, p1y, ex, ey);
          prevQCx = p1x;
          prevQCy = p1y;
          prevCC2x = prevCC2y = null;
          cx = ex;
          cy = ey;
        }
        break;
      }
      case 'T':
      case 't': {
        // Expand T to Q with an explicit control point (reflection of the
        // previous quadratic's control across the current point). Avoids
        // pdf-lib 1.17's buggy T handler, which breaks chained T commands.
        const rel = op === 't';
        for (let i = 0; i < args.length; i += 2) {
          const p1x: number = prevQCx === null ? cx : 2 * cx - prevQCx;
          const p1y: number = prevQCy === null ? cy : 2 * cy - prevQCy;
          const ex = rel ? cx + args[i]! : args[i]!;
          const ey = rel ? cy + args[i + 1]! : args[i + 1]!;
          opsList.push(OP_Q);
          coordsList.push(p1x, p1y, ex, ey);
          prevQCx = p1x;
          prevQCy = p1y;
          prevCC2x = prevCC2y = null;
          cx = ex;
          cy = ey;
        }
        break;
      }
      case 'A':
      case 'a': {
        const rel = op === 'a';
        for (let i = 0; i < args.length; i += 7) {
          const rx = args[i]!;
          const ry = args[i + 1]!;
          const rot = args[i + 2]!;
          const large = args[i + 3]!;
          const sweep = args[i + 4]!;
          const ex = rel ? cx + args[i + 5]! : args[i + 5]!;
          const ey = rel ? cy + args[i + 6]! : args[i + 6]!;
          opsList.push(OP_A);
          coordsList.push(rx, ry, rot, large, sweep, ex, ey);
          cx = ex;
          cy = ey;
        }
        clearControlMemory();
        break;
      }
      case 'Z':
      case 'z': {
        opsList.push(OP_Z);
        cx = startX;
        cy = startY;
        clearControlMemory();
        break;
      }
      default:
        // Unknown command — drop.
        break;
    }
  }

  const out: CompiledPath = { ops: new Uint8Array(opsList), coords: new Float64Array(coordsList) };
  if (compiled.size >= MAX_COMPILED) compiled.clear();
  compiled.set(d, out);
  return out;
}

function fmt(n: number): string {
  // Round to 3 decimals, drop trailing zeros.
  if (!Number.isFinite(n)) return '0';
  const r = Math.round(n * 1000) / 1000;
  if (r === 0) return '0';
  return r.toString();
}

// Transform the path. Output uses only absolute commands with a conservative
// whitespace policy that is round-trippable through any SVG consumer.
//
// Smooth-curve shorthands `T`/`t` and `S`/`s` are pre-expanded to explicit
// `Q`/`C` commands during compilation. pdf-lib 1.17's SVG path parser has a
// bug in its `T` handler that miscomputes the implicit control point for
// *chained* T commands, producing ink-splatter artifacts on MathJax font
// glyphs (which use long T runs). Expanding keeps output portable.
export function transformPath(d: string, matrix: AffineMatrix): string {
  if (matrix === IDENTITY) return d;
  const { ops, coords } = compilePath(d);
  const a = matrix[0];
  const b = matrix[1];
  const c = matrix[2];
  const dm = matrix[3];
  const e = matrix[4];
  const f = matrix[5];
  const nOps = ops.length;
  let out = '';
  let ci = 0;

  if (b === 0 && c === 0) {
    // Axis-aligned fast path (100% of MathJax <use> transforms: scale + translate).
    for (let i = 0; i < nOps; i++) {
      switch (ops[i]) {
        case OP_M:
          out += 'M' + fmt(a * coords[ci++]! + e) + ' ' + fmt(dm * coords[ci++]! + f);
          break;
        case OP_L:
          out += 'L' + fmt(a * coords[ci++]! + e) + ' ' + fmt(dm * coords[ci++]! + f);
          break;
        case OP_Q:
          out += 'Q'
            + fmt(a * coords[ci++]! + e) + ' ' + fmt(dm * coords[ci++]! + f) + ' '
            + fmt(a * coords[ci++]! + e) + ' ' + fmt(dm * coords[ci++]! + f);
          break;
        case OP_C:
          out += 'C'
            + fmt(a * coords[ci++]! + e) + ' ' + fmt(dm * coords[ci++]! + f) + ' '
            + fmt(a * coords[ci++]! + e) + ' ' + fmt(dm * coords[ci++]! + f) + ' '
            + fmt(a * coords[ci++]! + e) + ' ' + fmt(dm * coords[ci++]! + f);
          break;
        case OP_A: {
          const rx = coords[ci++]!;
          const ry = coords[ci++]!;
          const rot = coords[ci++]!;
          const large = coords[ci++]!;
          const sweep = coords[ci++]!;
          const ex = coords[ci++]!;
          const ey = coords[ci++]!;
          out += 'A' + fmt(Math.abs(a * rx)) + ' ' + fmt(Math.abs(dm * ry)) + ' '
            + fmt(rot) + ' ' + fmt(large) + ' ' + fmt(sweep) + ' '
            + fmt(a * ex + e) + ' ' + fmt(dm * ey + f);
          break;
        }
        case OP_Z:
          out += 'Z';
          break;
      }
    }
    return out;
  }

  for (let i = 0; i < nOps; i++) {
    switch (ops[i]) {
      case OP_M: {
        const x = coords[ci++]!, y = coords[ci++]!;
        out += 'M' + fmt(a * x + c * y + e) + ' ' + fmt(b * x + dm * y + f);
        break;
      }
      case OP_L: {
        const x = coords[ci++]!, y = coords[ci++]!;
        out += 'L' + fmt(a * x + c * y + e) + ' ' + fmt(b * x + dm * y + f);
        break;
      }
      case OP_Q: {
        const x1 = coords[ci++]!, y1 = coords[ci++]!;
        const x2 = coords[ci++]!, y2 = coords[ci++]!;
        out += 'Q'
          + fmt(a * x1 + c * y1 + e) + ' ' + fmt(b * x1 + dm * y1 + f) + ' '
          + fmt(a * x2 + c * y2 + e) + ' ' + fmt(b * x2 + dm * y2 + f);
        break;
      }
      case OP_C: {
        const x1 = coords[ci++]!, y1 = coords[ci++]!;
        const x2 = coords[ci++]!, y2 = coords[ci++]!;
        const x3 = coords[ci++]!, y3 = coords[ci++]!;
        out += 'C'
          + fmt(a * x1 + c * y1 + e) + ' ' + fmt(b * x1 + dm * y1 + f) + ' '
          + fmt(a * x2 + c * y2 + e) + ' ' + fmt(b * x2 + dm * y2 + f) + ' '
          + fmt(a * x3 + c * y3 + e) + ' ' + fmt(b * x3 + dm * y3 + f);
        break;
      }
      case OP_A: {
        const rx = coords[ci++]!;
        const ry = coords[ci++]!;
        const rot = coords[ci++]!;
        const large = coords[ci++]!;
        const sweep = coords[ci++]!;
        const ex = coords[ci++]!;
        const ey = coords[ci++]!;
        out += 'A' + fmt(Math.abs(a * rx + c * ry)) + ' ' + fmt(Math.abs(b * rx + dm * ry)) + ' '
          + fmt(rot) + ' ' + fmt(large) + ' ' + fmt(sweep) + ' '
          + fmt(a * ex + c * ey + e) + ' ' + fmt(b * ex + dm * ey + f);
        break;
      }
      case OP_Z:
        out += 'Z';
        break;
    }
  }
  return out;
}

// Parse an SVG `transform="..."` attribute value.
const TRANSFORM_FN_RE = /(matrix|translate|scale|rotate|skewX|skewY)\s*\(([^)]*)\)/g;
const SPLIT_NUMS_RE = /[\s,]+/;

export function parseSvgTransform(attr: string): AffineMatrix {
  let m: AffineMatrix = IDENTITY;
  TRANSFORM_FN_RE.lastIndex = 0;
  let match: RegExpExecArray | null;
  while ((match = TRANSFORM_FN_RE.exec(attr)) !== null) {
    const fn = match[1]!;
    const nums = match[2]!.split(SPLIT_NUMS_RE).filter(Boolean).map(Number);
    let step: AffineMatrix = IDENTITY;
    switch (fn) {
      case 'matrix':
        if (nums.length === 6) {
          step = [nums[0]!, nums[1]!, nums[2]!, nums[3]!, nums[4]!, nums[5]!];
        }
        break;
      case 'translate':
        step = translate(nums[0] ?? 0, nums[1] ?? 0);
        break;
      case 'scale':
        step = scale(nums[0] ?? 1, nums[1] ?? nums[0] ?? 1);
        break;
      case 'rotate': {
        const rad = (nums[0] ?? 0) * (Math.PI / 180);
        const cos = Math.cos(rad);
        const sin = Math.sin(rad);
        if (nums.length >= 3) {
          const tx = nums[1]!;
          const ty = nums[2]!;
          step = multiply(translate(tx, ty), multiply([cos, sin, -sin, cos, 0, 0], translate(-tx, -ty)));
        } else {
          step = [cos, sin, -sin, cos, 0, 0];
        }
        break;
      }
      case 'skewX': {
        const t = Math.tan((nums[0] ?? 0) * (Math.PI / 180));
        step = [1, 0, t, 1, 0, 0];
        break;
      }
      case 'skewY': {
        const t = Math.tan((nums[0] ?? 0) * (Math.PI / 180));
        step = [1, t, 0, 1, 0, 0];
        break;
      }
    }
    m = multiply(m, step);
  }
  return m;
}
