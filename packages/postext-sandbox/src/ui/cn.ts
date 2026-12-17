export type ClassValue =
  | string
  | number
  | bigint
  | boolean
  | null
  | undefined
  | ClassValue[]
  | { [className: string]: unknown };

function flatten(input: ClassValue, out: string[]): void {
  if (!input || typeof input === 'boolean') return;
  if (typeof input === 'string' || typeof input === 'number' || typeof input === 'bigint') {
    out.push(String(input));
  } else if (Array.isArray(input)) {
    for (let i = 0; i < input.length; i++) flatten(input[i], out);
  } else {
    for (const key in input) {
      if (Object.hasOwn(input, key) && input[key]) out.push(key);
    }
  }
}

const EXACT: Record<string, string> = {
  block: 'display', 'inline-block': 'display', inline: 'display', flex: 'display',
  'inline-flex': 'display', table: 'display', 'inline-table': 'display', grid: 'display',
  'inline-grid': 'display', contents: 'display', 'list-item': 'display', hidden: 'display',
  'flow-root': 'display',
  static: 'pos', fixed: 'pos', absolute: 'pos', relative: 'pos', sticky: 'pos',
  visible: 'vis', invisible: 'vis', collapse: 'vis',
  isolate: 'iso', 'isolation-auto': 'iso',
  uppercase: 'case', lowercase: 'case', capitalize: 'case', 'normal-case': 'case',
  underline: 'deco', overline: 'deco', 'line-through': 'deco', 'no-underline': 'deco',
  italic: 'fstyle', 'not-italic': 'fstyle',
  truncate: 'truncate',
  border: 'bw', rounded: 'rad', shadow: 'sh', ring: 'rw', outline: 'ow',
  transition: 'tr', shrink: 'shrink', grow: 'grow',
  'sr-only': 'sr', 'not-sr-only': 'sr',
  resize: 'resize', 'resize-none': 'resize', 'resize-x': 'resize', 'resize-y': 'resize',
  'box-border': 'box', 'box-content': 'box',
  'divide-x': 'div-x', 'divide-y': 'div-y',
  antialiased: 'smooth', 'subpixel-antialiased': 'smooth',
};

const CLEARS: Record<string, readonly string[]> = {
  p: ['px', 'py', 'pt', 'pr', 'pb', 'pl', 'ps', 'pe'],
  px: ['pl', 'pr', 'ps', 'pe'],
  py: ['pt', 'pb'],
  m: ['mx', 'my', 'mt', 'mr', 'mb', 'ml', 'ms', 'me'],
  mx: ['ml', 'mr', 'ms', 'me'],
  my: ['mt', 'mb'],
  size: ['w', 'h'],
  inset: ['inset-x', 'inset-y', 'top', 'right', 'bottom', 'left', 'start', 'end'],
  'inset-x': ['left', 'right', 'start', 'end'],
  'inset-y': ['top', 'bottom'],
  gap: ['gap-x', 'gap-y'],
  overflow: ['overflow-x', 'overflow-y'],
  bw: ['bw-x', 'bw-y', 'bw-t', 'bw-r', 'bw-b', 'bw-l', 'bw-s', 'bw-e'],
  'bw-x': ['bw-l', 'bw-r', 'bw-s', 'bw-e'],
  'bw-y': ['bw-t', 'bw-b'],
  bc: ['bc-x', 'bc-y', 'bc-t', 'bc-r', 'bc-b', 'bc-l', 'bc-s', 'bc-e'],
  'bc-x': ['bc-l', 'bc-r', 'bc-s', 'bc-e'],
  'bc-y': ['bc-t', 'bc-b'],
  rad: [
    'rad-t', 'rad-r', 'rad-b', 'rad-l', 'rad-s', 'rad-e',
    'rad-tl', 'rad-tr', 'rad-br', 'rad-bl', 'rad-ss', 'rad-se', 'rad-ee', 'rad-es',
  ],
  'rad-t': ['rad-tl', 'rad-tr'],
  'rad-b': ['rad-bl', 'rad-br'],
  'rad-l': ['rad-tl', 'rad-bl'],
  'rad-r': ['rad-tr', 'rad-br'],
  'rad-s': ['rad-ss', 'rad-es'],
  'rad-e': ['rad-se', 'rad-ee'],
  'text-sz': ['leading'],
  flex: ['grow', 'shrink', 'basis'],
  truncate: ['text-over', 'whitespace', 'overflow', 'overflow-x', 'overflow-y'],
  scale: ['scale-x', 'scale-y', 'scale-z'],
};

const SPACING_RE = /^(?:px|auto|full|screen|[sld]vh|min|max|fit|\d+(?:\.\d+)?(?:\/\d+)?|\[.*\]|\(.*\))$/;
const NUM_LEN_RE = /^(?:\d+(?:\.\d+)?|\[(?:length:[^\]]*|(?:\d|\.|calc\(|clamp\(|min\(|max\()[^\]]*)\]|\(length:[^)]*\))$/;
const TEXT_SIZE_RE = /^(?:xs|sm|base|lg|xl|[2-9]xl|\[(?:length:[^\]]*|(?:\d|\.|calc\(|clamp\(|min\(|max\()[^\]]*)\]|\(length:[^)]*\))(?:\/.+)?$/;
const SIMPLE_PREFIX_RE = /^(min-w|min-h|max-w|max-h|inset-x|inset-y|gap-x|gap-y|overflow-x|overflow-y|grid-cols|grid-rows|col-start|col-end|row-start|row-end|justify-items|justify-self|place-content|place-items|place-self|pointer-events|underline-offset|translate-x|translate-y|translate-z|scale-x|scale-y|scale-z|w|h|size|inset|top|right|bottom|left|start|end|gap|overflow|leading|tracking|whitespace|cursor|opacity|z|items|justify|self|content|shrink|grow|basis|order|transition|duration|ease|animate|select|touch|accent|align|indent|rotate)-/;
const BOX_SPACING_RE = /^(p[xytrblse]?|m[xytrblse]?)-(.+)$/;

function splitMod(token: string): [mod: string, base: string] {
  let depth = 0;
  let lastColon = -1;
  for (let i = 0; i < token.length; i++) {
    const c = token[i];
    if (c === '[' || c === '(') depth++;
    else if (c === ']' || c === ')') depth = depth > 0 ? depth - 1 : 0;
    else if (c === ':' && depth === 0) lastColon = i;
  }
  const mod = lastColon === -1 ? '' : token.slice(0, lastColon + 1);
  let base = lastColon === -1 ? token : token.slice(lastColon + 1);
  let imp = '';
  if (base.endsWith('!')) { imp = '!'; base = base.slice(0, -1); }
  else if (base.startsWith('!')) { imp = '!'; base = base.slice(1); }
  if (base.startsWith('-') && base.length > 1 && base[1] !== '-') base = base.slice(1);
  return [mod + imp, base];
}

function classify(base: string): string | null {
  const exact = EXACT[base];
  if (exact) return exact;
  if (base.startsWith('[')) {
    const colon = base.indexOf(':');
    return colon > 1 ? `arb:${base.slice(1, colon)}` : null;
  }
  const sp = BOX_SPACING_RE.exec(base);
  if (sp) return SPACING_RE.test(sp[2]!) ? sp[1]! : null;
  const sim = SIMPLE_PREFIX_RE.exec(base);
  if (sim) return sim[1]!;

  if (base.startsWith('text-')) {
    const v = base.slice(5);
    if (/^(?:left|center|right|justify|start|end)$/.test(v)) return 'text-align';
    if (/^(?:wrap|nowrap|balance|pretty)$/.test(v)) return 'text-wrap';
    if (v === 'ellipsis' || v === 'clip') return 'text-over';
    if (TEXT_SIZE_RE.test(v)) return 'text-sz';
    return 'text-c';
  }
  if (base.startsWith('border-')) {
    const v = base.slice(7);
    if (v === 'collapse' || v === 'separate') return 'b-col';
    if (/^(?:solid|dashed|dotted|double|hidden|none)$/.test(v)) return 'b-st';
    const side = /^([xytrblse])(?:-(.+))?$/.exec(v);
    if (side) return !side[2] || NUM_LEN_RE.test(side[2]) ? `bw-${side[1]}` : `bc-${side[1]}`;
    return NUM_LEN_RE.test(v) ? 'bw' : 'bc';
  }
  if (base.startsWith('bg-')) {
    const v = base.slice(3);
    if (/^(?:fixed|local|scroll)$/.test(v)) return 'bg-att';
    if (v.startsWith('clip-')) return 'bg-clip';
    if (v.startsWith('origin-')) return 'bg-org';
    if (/^(?:auto|cover|contain)$/.test(v)) return 'bg-sz';
    if (v === 'repeat' || v === 'no-repeat' || v.startsWith('repeat-')) return 'bg-rep';
    if (/^(?:none|linear-|radial-|conic-|gradient-)/.test(v)) return 'bg-img';
    if (/^(?:top|bottom|left|right|center)/.test(v)) return 'bg-pos';
    return 'bg-c';
  }
  if (base.startsWith('outline-')) {
    const v = base.slice(8);
    if (v.startsWith('offset-')) return 'o-off';
    if (/^(?:none|hidden|solid|dashed|dotted|double)$/.test(v)) return 'o-st';
    return NUM_LEN_RE.test(v) ? 'ow' : 'oc';
  }
  if (base.startsWith('ring-')) {
    const v = base.slice(5);
    if (v === 'inset') return 'r-in';
    if (v.startsWith('offset-')) return NUM_LEN_RE.test(v.slice(7)) ? 'ro-w' : 'ro-c';
    return NUM_LEN_RE.test(v) ? 'rw' : 'rc';
  }
  if (base.startsWith('rounded-')) {
    const d = /^(tl|tr|br|bl|ss|se|ee|es|[trblse])(?:-|$)/.exec(base.slice(8));
    return d ? `rad-${d[1]}` : 'rad';
  }
  if (base.startsWith('font-')) {
    const v = base.slice(5);
    if (v.startsWith('stretch-')) return 'fstretch';
    if (/^(?:sans|serif|mono|display)$/.test(v) || v.startsWith('[family-name:')) return 'ffam';
    return 'fw';
  }
  if (base.startsWith('flex-')) {
    const v = base.slice(5);
    if (/^(?:row|row-reverse|col|col-reverse)$/.test(v)) return 'fdir';
    if (/^(?:wrap|wrap-reverse|nowrap)$/.test(v)) return 'fwrap';
    return 'flex';
  }
  if (base.startsWith('shadow-')) {
    const v = base.slice(7);
    return /^(?:none|2xs|xs|sm|md|lg|xl|2xl|inner|\[(?:shadow:)?\d)/.test(v) ? 'sh' : 'sh-c';
  }
  if (base.startsWith('break-')) return /^(?:normal|words|all|keep)$/.test(base.slice(6)) ? 'break' : null;
  if (base.startsWith('object-')) return /^(?:contain|cover|fill|none|scale-down)$/.test(base.slice(7)) ? 'obj-fit' : 'obj-pos';
  if (base.startsWith('list-')) return /^(?:inside|outside)$/.test(base.slice(5)) ? 'list-pos' : 'list-type';
  if (base.startsWith('scale-')) return 'scale';
  if (base.startsWith('space-')) {
    const v = base.slice(6);
    if (v === 'x-reverse') return 'sp-xr';
    if (v === 'y-reverse') return 'sp-yr';
    return v.startsWith('x-') ? 'sp-x' : v.startsWith('y-') ? 'sp-y' : null;
  }
  if (base.startsWith('divide-')) {
    const v = base.slice(7);
    if (v === 'x-reverse') return 'div-xr';
    if (v === 'y-reverse') return 'div-yr';
    if (v.startsWith('x-')) return 'div-x';
    if (v.startsWith('y-')) return 'div-y';
    if (/^(?:solid|dashed|dotted|double|none)$/.test(v)) return 'div-st';
    return 'div-c';
  }
  if (/^(?:col|row)-(?:auto|span-)/.test(base)) return base.slice(0, 3);
  return null;
}

function mergeClasses(raw: string): string {
  const tokens = raw.trim().split(/\s+/);
  if (tokens.length <= 1) return tokens[0] ?? '';
  const seen = new Set<string>();
  const kept: string[] = [];
  for (let i = tokens.length - 1; i >= 0; i--) {
    const tok = tokens[i]!;
    const [mod, base] = splitMod(tok);
    const group = classify(base);
    if (!group) {
      kept.push(tok);
      continue;
    }
    const key = mod + group;
    if (seen.has(key)) continue;
    kept.push(tok);
    seen.add(key);
    const clears = CLEARS[group];
    if (clears) {
      for (let j = 0; j < clears.length; j++) seen.add(mod + clears[j]!);
    }
  }
  kept.reverse();
  return kept.join(' ');
}

/** Merge Tailwind utility classes, letting later classes win over earlier
 *  conflicting ones (e.g. a caller's `px-2` over a primitive's `px-3`). */
export function cn(...inputs: ClassValue[]): string {
  const parts: string[] = [];
  for (let i = 0; i < inputs.length; i++) flatten(inputs[i], parts);
  return mergeClasses(parts.join(' '));
}
