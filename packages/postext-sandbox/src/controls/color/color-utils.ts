export type ColorMode = 'hex' | 'rgb' | 'cmyk' | 'hsl' | 'spot';
export type RGB = { r: number; g: number; b: number };
export type HSL = { h: number; s: number; l: number };
export type HSV = { h: number; s: number; v: number };
export type CMYK = { c: number; m: number; y: number; k: number };

interface ParsedSrgb {
  /** sRGB channels in [0, 255]. */
  r: number;
  g: number;
  b: number;
  /** Alpha in [0, 1]. */
  a: number;
}

export function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v));
}

// --- CSS Color 4 named colours (all 148 standard keywords) ---

const NAMED_COLORS: Record<string, string> = {
  aliceblue: 'f0f8ff', antiquewhite: 'faebd7', aqua: '00ffff', aquamarine: '7fffd4',
  azure: 'f0ffff', beige: 'f5f5dc', bisque: 'ffe4c4', black: '000000',
  blanchedalmond: 'ffebcd', blue: '0000ff', blueviolet: '8a2be2', brown: 'a52a2a',
  burlywood: 'deb887', cadetblue: '5f9ea0', chartreuse: '7fff00', chocolate: 'd2691e',
  coral: 'ff7f50', cornflowerblue: '6495ed', cornsilk: 'fff8dc', crimson: 'dc143c',
  cyan: '00ffff', darkblue: '00008b', darkcyan: '008b8b', darkgoldenrod: 'b8860b',
  darkgray: 'a9a9a9', darkgreen: '006400', darkgrey: 'a9a9a9', darkkhaki: 'bdb76b',
  darkmagenta: '8b008b', darkolivegreen: '556b2f', darkorange: 'ff8c00', darkorchid: '9932cc',
  darkred: '8b0000', darksalmon: 'e9967a', darkseagreen: '8fbc8f', darkslateblue: '483d8b',
  darkslategray: '2f4f4f', darkslategrey: '2f4f4f', darkturquoise: '00ced1', darkviolet: '9400d3',
  deeppink: 'ff1493', deepskyblue: '00bfff', dimgray: '696969', dimgrey: '696969',
  dodgerblue: '1e90ff', firebrick: 'b22222', floralwhite: 'fffaf0', forestgreen: '228b22',
  fuchsia: 'ff00ff', gainsboro: 'dcdcdc', ghostwhite: 'f8f8ff', gold: 'ffd700',
  goldenrod: 'daa520', gray: '808080', green: '008000', greenyellow: 'adff2f',
  grey: '808080', honeydew: 'f0fff0', hotpink: 'ff69b4', indianred: 'cd5c5c',
  indigo: '4b0082', ivory: 'fffff0', khaki: 'f0e68c', lavender: 'e6e6fa',
  lavenderblush: 'fff0f5', lawngreen: '7cfc00', lemonchiffon: 'fffacd', lightblue: 'add8e6',
  lightcoral: 'f08080', lightcyan: 'e0ffff', lightgoldenrodyellow: 'fafad2', lightgray: 'd3d3d3',
  lightgreen: '90ee90', lightgrey: 'd3d3d3', lightpink: 'ffb6c1', lightsalmon: 'ffa07a',
  lightseagreen: '20b2aa', lightskyblue: '87cefa', lightslategray: '778899', lightslategrey: '778899',
  lightsteelblue: 'b0c4de', lightyellow: 'ffffe0', lime: '00ff00', limegreen: '32cd32',
  linen: 'faf0e6', magenta: 'ff00ff', maroon: '800000', mediumaquamarine: '66cdaa',
  mediumblue: '0000cd', mediumorchid: 'ba55d3', mediumpurple: '9370db', mediumseagreen: '3cb371',
  mediumslateblue: '7b68ee', mediumspringgreen: '00fa9a', mediumturquoise: '48d1cc', mediumvioletred: 'c71585',
  midnightblue: '191970', mintcream: 'f5fffa', mistyrose: 'ffe4e1', moccasin: 'ffe4b5',
  navajowhite: 'ffdead', navy: '000080', oldlace: 'fdf5e6', olive: '808000',
  olivedrab: '6b8e23', orange: 'ffa500', orangered: 'ff4500', orchid: 'da70d6',
  palegoldenrod: 'eee8aa', palegreen: '98fb98', paleturquoise: 'afeeee', palevioletred: 'db7093',
  papayawhip: 'ffefd5', peachpuff: 'ffdab9', peru: 'cd853f', pink: 'ffc0cb',
  plum: 'dda0dd', powderblue: 'b0e0e6', purple: '800080', rebeccapurple: '663399',
  red: 'ff0000', rosybrown: 'bc8f8f', royalblue: '4169e1', saddlebrown: '8b4513',
  salmon: 'fa8072', sandybrown: 'f4a460', seagreen: '2e8b57', seashell: 'fff5ee',
  sienna: 'a0522d', silver: 'c0c0c0', skyblue: '87ceeb', slateblue: '6a5acd',
  slategray: '708090', slategrey: '708090', snow: 'fffafa', springgreen: '00ff7f',
  steelblue: '4682b4', tan: 'd2b48c', teal: '008080', thistle: 'd8bfd8',
  tomato: 'ff6347', turquoise: '40e0d0', violet: 'ee82ee', wheat: 'f5deb3',
  white: 'ffffff', whitesmoke: 'f5f5f5', yellow: 'ffff00', yellowgreen: '9acd32',
};

// --- Zero-dependency CSS colour parser ---

function isHexString(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    const isDigit = c >= 48 && c <= 57;
    const isLower = c >= 97 && c <= 102;
    if (!isDigit && !isLower) return false;
  }
  return s.length > 0;
}

function parseHexColor(raw: string): ParsedSrgb | null {
  const hex = raw.slice(1);
  if (!isHexString(hex)) return null;
  if (hex.length === 3 || hex.length === 4) {
    const r = parseInt(hex[0]! + hex[0]!, 16);
    const g = parseInt(hex[1]! + hex[1]!, 16);
    const b = parseInt(hex[2]! + hex[2]!, 16);
    const a = hex.length === 4 ? parseInt(hex[3]! + hex[3]!, 16) / 255 : 1;
    return { r, g, b, a };
  }
  if (hex.length === 6 || hex.length === 8) {
    const r = parseInt(hex.slice(0, 2), 16);
    const g = parseInt(hex.slice(2, 4), 16);
    const b = parseInt(hex.slice(4, 6), 16);
    const a = hex.length === 8 ? parseInt(hex.slice(6, 8), 16) / 255 : 1;
    return { r, g, b, a };
  }
  return null;
}

function parseNumberOrPercent(token: string, percentScale: number): number | null {
  if (token === 'none') return 0;
  if (token.endsWith('%')) {
    const n = Number(token.slice(0, -1));
    return Number.isFinite(n) ? (n / 100) * percentScale : null;
  }
  const n = Number(token);
  return Number.isFinite(n) ? n : null;
}

function parseAngleDegrees(token: string): number | null {
  if (token === 'none') return 0;
  let scale = 1;
  let num = token;
  if (token.endsWith('deg')) { num = token.slice(0, -3); }
  else if (token.endsWith('grad')) { num = token.slice(0, -4); scale = 0.9; }
  else if (token.endsWith('rad')) { num = token.slice(0, -3); scale = 180 / Math.PI; }
  else if (token.endsWith('turn')) { num = token.slice(0, -4); scale = 360; }
  if (!num) return null;
  const n = Number(num);
  return Number.isFinite(n) ? n * scale : null;
}

function splitFnArgs(inner: string): { parts: string[]; alpha: string | null } | null {
  const trimmed = inner.trim();
  if (!trimmed) return null;
  if (trimmed.includes(',')) {
    const items = trimmed.split(',').map((s) => s.trim()).filter(Boolean);
    if (items.length === 3) return { parts: items, alpha: null };
    if (items.length === 4) return { parts: items.slice(0, 3), alpha: items[3]! };
    return null;
  }
  const slashIdx = trimmed.indexOf('/');
  const left = (slashIdx >= 0 ? trimmed.slice(0, slashIdx) : trimmed).trim();
  const alpha = slashIdx >= 0 ? trimmed.slice(slashIdx + 1).trim() : null;
  if (alpha !== null && (!alpha || alpha.includes('/'))) return null;
  const parts = left.split(/\s+/).filter(Boolean);
  return { parts, alpha };
}

function linearToSrgbByte(c: number): number {
  const clamped = clamp(c, 0, 1);
  const gamma = clamped <= 0.0031308 ? 12.92 * clamped : 1.055 * (clamped ** (1 / 2.4)) - 0.055;
  return Math.round(clamp(gamma * 255, 0, 255));
}

function oklabToSrgb(L: number, a: number, b: number, alpha: number): ParsedSrgb {
  const l_ = L + 0.3963377774 * a + 0.2158037573 * b;
  const m_ = L - 0.1055613458 * a - 0.0638541728 * b;
  const s_ = L - 0.0894841775 * a - 1.2914855480 * b;
  const l = l_ * l_ * l_;
  const m = m_ * m_ * m_;
  const s = s_ * s_ * s_;
  const rLin = +4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
  const gLin = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
  const bLin = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s;
  return { r: linearToSrgbByte(rLin), g: linearToSrgbByte(gLin), b: linearToSrgbByte(bLin), a: alpha };
}

function parseCssColor(value: string): ParsedSrgb | null {
  const s = value.trim().toLowerCase();
  if (!s) return null;
  if (s === 'transparent') return { r: 0, g: 0, b: 0, a: 0 };
  if (s.startsWith('#')) return parseHexColor(s);
  const named = NAMED_COLORS[s];
  if (named) return parseHexColor(`#${named}`);

  const open = s.indexOf('(');
  if (open < 0 || !s.endsWith(')')) return null;
  const fn = s.slice(0, open).trim();
  const inner = s.slice(open + 1, -1);
  const args = splitFnArgs(inner);
  if (!args) return null;

  const parsedAlpha = args.alpha !== null ? parseNumberOrPercent(args.alpha, 1) : 1;
  if (parsedAlpha === null) return null;
  const a = clamp(parsedAlpha, 0, 1);

  if (fn === 'rgb' || fn === 'rgba') {
    if (args.parts.length !== 3) return null;
    const r = parseNumberOrPercent(args.parts[0]!, 255);
    const g = parseNumberOrPercent(args.parts[1]!, 255);
    const b = parseNumberOrPercent(args.parts[2]!, 255);
    if (r === null || g === null || b === null) return null;
    return { r: Math.round(clamp(r, 0, 255)), g: Math.round(clamp(g, 0, 255)), b: Math.round(clamp(b, 0, 255)), a };
  }

  if (fn === 'hsl' || fn === 'hsla') {
    if (args.parts.length !== 3) return null;
    const h = parseAngleDegrees(args.parts[0]!);
    const sat = parseNumberOrPercent(args.parts[1]!, 100);
    const lig = parseNumberOrPercent(args.parts[2]!, 100);
    if (h === null || sat === null || lig === null) return null;
    const rgb = hslToRgb({ h, s: sat, l: lig });
    return { ...rgb, a };
  }

  if (fn === 'hwb') {
    if (args.parts.length !== 3) return null;
    const h = parseAngleDegrees(args.parts[0]!);
    const w = parseNumberOrPercent(args.parts[1]!, 100);
    const bk = parseNumberOrPercent(args.parts[2]!, 100);
    if (h === null || w === null || bk === null) return null;
    const wn = clamp(w, 0, 100) / 100;
    const bn = clamp(bk, 0, 100) / 100;
    if (wn + bn >= 1) {
      const gray = Math.round((wn / (wn + bn)) * 255);
      return { r: gray, g: gray, b: gray, a };
    }
    const base = hslToRgb({ h, s: 100, l: 50 });
    const scale = 1 - wn - bn;
    return {
      r: Math.round(clamp((base.r / 255 * scale + wn) * 255, 0, 255)),
      g: Math.round(clamp((base.g / 255 * scale + wn) * 255, 0, 255)),
      b: Math.round(clamp((base.b / 255 * scale + wn) * 255, 0, 255)),
      a,
    };
  }

  if (fn === 'oklab' || fn === 'oklch') {
    if (args.parts.length !== 3) return null;
    const L = parseNumberOrPercent(args.parts[0]!, 1);
    if (L === null) return null;
    if (fn === 'oklab') {
      const ca = parseNumberOrPercent(args.parts[1]!, 0.4);
      const cb = parseNumberOrPercent(args.parts[2]!, 0.4);
      if (ca === null || cb === null) return null;
      return oklabToSrgb(L, ca, cb, a);
    }
    const C = parseNumberOrPercent(args.parts[1]!, 0.4);
    const H = parseAngleDegrees(args.parts[2]!);
    if (C === null || H === null) return null;
    const rad = (H * Math.PI) / 180;
    return oklabToSrgb(L, C * Math.cos(rad), C * Math.sin(rad), a);
  }

  if (fn === 'color') {
    if (args.parts.length !== 4) return null;
    const space = args.parts[0]!;
    const c1 = parseNumberOrPercent(args.parts[1]!, 1);
    const c2 = parseNumberOrPercent(args.parts[2]!, 1);
    const c3 = parseNumberOrPercent(args.parts[3]!, 1);
    if (c1 === null || c2 === null || c3 === null) return null;
    if (space === 'srgb') {
      return {
        r: Math.round(clamp(c1 * 255, 0, 255)),
        g: Math.round(clamp(c2 * 255, 0, 255)),
        b: Math.round(clamp(c3 * 255, 0, 255)),
        a,
      };
    }
    if (space === 'srgb-linear') {
      return { r: linearToSrgbByte(c1), g: linearToSrgbByte(c2), b: linearToSrgbByte(c3), a };
    }
  }

  return null;
}

// --- Alpha helpers ---

/** A colour value that is not a 6- or 8-digit hex (`#rgb`, `#rgba`,
 *  `rgb()` / `rgba()`, which a hand-written config may use) as sRGB channels
 *  and alpha; null when it does not parse. */
function parseOtherColor(value: string): { hex6: string; alpha: number } | null {
  const c = parseCssColor(value);
  if (!c) return null;
  return {
    hex6: rgbToHex(c),
    alpha: Math.round(c.a * 100),
  };
}

/** Extract alpha (0–100) from 8-digit hex or 'transparent'. 6-digit hex → 100.
 *  Other colour strings (`#rgba`, `rgba()`) are parsed. */
export function hexAlpha(hex: string): number {
  if (!hex || hex === 'transparent') return 0;
  const clean = hex.replace('#', '');
  if (clean.length === 8) {
    return Math.round((parseInt(clean.slice(6, 8), 16) / 255) * 100);
  }
  if (hex.startsWith('#') && clean.length === 6) return 100;
  return parseOtherColor(hex)?.alpha ?? 100;
}

/** Strip alpha from hex, returning 6-digit hex. 'transparent' → '#000000'.
 *  Other colour strings (`#rgb`, `#rgba`, `rgba()`) are converted. */
export function hexWithoutAlpha(hex: string): string {
  if (!hex || hex === 'transparent') return '#000000';
  const clean = hex.replace('#', '');
  if (hex.startsWith('#') && (clean.length === 6 || clean.length === 8)) return `#${clean.slice(0, 6)}`;
  return parseOtherColor(hex)?.hex6 ?? `#${clean.slice(0, 6)}`;
}

/** Combine 6-digit hex + alpha (0–100) into output. alpha=0 → 'transparent', alpha=100 → 6-digit hex */
export function hexWithAlpha(hex6: string, alpha: number): string {
  if (alpha <= 0) return 'transparent';
  if (alpha >= 100) return hex6.slice(0, 7); // ensure 6-digit
  const a = Math.round((alpha / 100) * 255).toString(16).padStart(2, '0');
  return `${hex6.slice(0, 7)}${a}`;
}

// --- sRGB & HSL conversions ---

export function hexToRgb(hex: string): RGB {
  const c = parseCssColor(hex);
  if (!c) throw new TypeError(`Could not parse ${hex} as a color.`);
  return { r: c.r, g: c.g, b: c.b };
}

export function rgbToHex(rgb: RGB): string {
  const r = Math.round(clamp(rgb.r, 0, 255)).toString(16).padStart(2, '0');
  const g = Math.round(clamp(rgb.g, 0, 255)).toString(16).padStart(2, '0');
  const b = Math.round(clamp(rgb.b, 0, 255)).toString(16).padStart(2, '0');
  return `#${r}${g}${b}`;
}

export function rgbToHsl(rgb: RGB): HSL {
  const r = rgb.r / 255;
  const g = rgb.g / 255;
  const b = rgb.b / 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  const l = (max + min) / 2;

  let h = 0;
  let s = 0;
  if (d !== 0) {
    s = l === 0 || l === 1 ? 0 : d / (1 - Math.abs(2 * l - 1));
    if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) * 60;
    else if (max === g) h = ((b - r) / d + 2) * 60;
    else h = ((r - g) / d + 4) * 60;
  }

  const roundedH = Math.round(h);
  return {
    h: roundedH === 360 ? 0 : roundedH,
    s: Math.round(clamp(s * 100, 0, 100)),
    l: Math.round(clamp(l * 100, 0, 100)),
  };
}

export function hslToRgb(hsl: HSL): RGB {
  const h = ((hsl.h % 360) + 360) % 360;
  const s = clamp(hsl.s, 0, 100) / 100;
  const l = clamp(hsl.l, 0, 100) / 100;
  const a = s * Math.min(l, 1 - l);
  const f = (n: number) => {
    const k = (n + h / 30) % 12;
    return l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
  };
  return {
    r: Math.round(clamp(f(0) * 255, 0, 255)),
    g: Math.round(clamp(f(8) * 255, 0, 255)),
    b: Math.round(clamp(f(4) * 255, 0, 255)),
  };
}

// --- Manual HSV conversions ---

export function rgbToHsv(rgb: RGB): HSV {
  const r = rgb.r / 255;
  const g = rgb.g / 255;
  const b = rgb.b / 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;

  let h = 0;
  if (d !== 0) {
    if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) * 60;
    else if (max === g) h = ((b - r) / d + 2) * 60;
    else h = ((r - g) / d + 4) * 60;
  }

  const s = max === 0 ? 0 : (d / max) * 100;
  const v = max * 100;

  return { h: Math.round(h), s: Math.round(s), v: Math.round(v) };
}

export function hsvToRgb(hsv: HSV): RGB {
  const h = hsv.h / 60;
  const s = hsv.s / 100;
  const v = hsv.v / 100;
  const c = v * s;
  const x = c * (1 - Math.abs(h % 2 - 1));
  const m = v - c;

  let r = 0, g = 0, b = 0;
  if (h >= 0 && h < 1) { r = c; g = x; }
  else if (h >= 1 && h < 2) { r = x; g = c; }
  else if (h >= 2 && h < 3) { g = c; b = x; }
  else if (h >= 3 && h < 4) { g = x; b = c; }
  else if (h >= 4 && h < 5) { r = x; b = c; }
  else { r = c; b = x; }

  return {
    r: Math.round((r + m) * 255),
    g: Math.round((g + m) * 255),
    b: Math.round((b + m) * 255),
  };
}

export function hexToHsv(hex: string): HSV {
  return rgbToHsv(hexToRgb(hex));
}

export function hsvToHex(hsv: HSV): string {
  return rgbToHex(hsvToRgb(hsv));
}

// --- Manual CMYK conversions ---

export function rgbToCmyk(rgb: RGB): CMYK {
  const r = rgb.r / 255;
  const g = rgb.g / 255;
  const b = rgb.b / 255;
  const k = 1 - Math.max(r, g, b);

  if (k >= 1) return { c: 0, m: 0, y: 0, k: 100 };

  return {
    c: Math.round(((1 - r - k) / (1 - k)) * 100),
    m: Math.round(((1 - g - k) / (1 - k)) * 100),
    y: Math.round(((1 - b - k) / (1 - k)) * 100),
    k: Math.round(k * 100),
  };
}

export function cmykToRgb(cmyk: CMYK): RGB {
  const c = cmyk.c / 100;
  const m = cmyk.m / 100;
  const y = cmyk.y / 100;
  const k = cmyk.k / 100;

  return {
    r: Math.round(255 * (1 - c) * (1 - k)),
    g: Math.round(255 * (1 - m) * (1 - k)),
    b: Math.round(255 * (1 - y) * (1 - k)),
  };
}

// --- Display formatting ---

export function formatColor(hex: string, mode: ColorMode): string {
  if (!hex) return 'transparent';
  const alpha = hexAlpha(hex);
  const hex6 = hexWithoutAlpha(hex);
  const alphaStr = alpha < 100 ? ` ${alpha}%` : '';

  switch (mode) {
    case 'hex':
    case 'spot':
      return hex === 'transparent' ? 'transparent' : `${hex6}${alphaStr}`;
    case 'rgb': {
      const { r, g, b } = hexToRgb(hex6);
      return `${r}, ${g}, ${b}${alphaStr}`;
    }
    case 'cmyk': {
      const { c, m, y, k } = rgbToCmyk(hexToRgb(hex6));
      return `${c}, ${m}, ${y}, ${k}${alphaStr}`;
    }
    case 'hsl': {
      const { h, s, l } = rgbToHsl(hexToRgb(hex6));
      return `${h}°, ${s}%, ${l}%${alphaStr}`;
    }
  }
}
