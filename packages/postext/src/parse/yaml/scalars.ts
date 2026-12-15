// Scalar parsing for YAML front matter, CSL-YAML and glossary blocks (#2183).
// Matches js-yaml's default safe schema (booleans, null, decimal/octal/hex/
// binary/base-60 numbers, .inf/.nan, UTC Date timestamps, and quoted escapes).

export class YamlSyntaxError extends Error {
  readonly reason: string;
  readonly mark: { line: number; column: number };

  constructor(reason: string, line: number, column: number) {
    super(`${reason} (${line + 1}:${column + 1})`);
    this.name = 'YamlSyntaxError';
    this.reason = reason;
    this.mark = { line, column };
  }
}

export interface QuotedResult {
  value: string;
  end: number;
  line: number;
  column: number;
}

const DATE_ONLY_RE = /^(\d{4})-(\d{2})-(\d{2})$/;
const TIMESTAMP_RE = /^(\d{4})-(\d{1,2})-(\d{1,2})(?:[Tt]|[ \t]+)(\d{1,2}):(\d{2}):(\d{2})(?:\.(\d+))?(?:[ \t]*(Z|z|[+-]\d{1,2}(?::(\d{2}))?))?$/;

const BIN_RE = /^[+-]?0b[01_]+$/;
const HEX_RE = /^[+-]?0x[0-9a-fA-F_]+$/;
const OCT_RE = /^[+-]?0[0-7_]+$/;
const DEC_INT_RE = /^[+-]?(?:0|[1-9][0-9_]*)$/;
const DEC_FLOAT_RE = /^[+-]?(?:(?:[0-9][0-9_]*\.[0-9_]*|\.[0-9][0-9_]*)(?:[eE][+-]?[0-9]+)?|[0-9][0-9_]*[eE][+-]?[0-9]+)$/;

function stripUnderscores(s: string): string {
  return s.includes('_') ? s.replace(/_/g, '') : s;
}

function parseSexagesimal(raw: string): number | undefined {
  if (!raw.includes(':')) return undefined;
  let sign = 1;
  let s = raw;
  if (s.startsWith('-')) { sign = -1; s = s.slice(1); }
  else if (s.startsWith('+')) { s = s.slice(1); }
  const parts = s.split(':');
  if (parts.length < 2) return undefined;
  const first = parts[0]!;
  if (!/^[1-9][0-9_]*$/.test(first)) return undefined;
  let total = Number(stripUnderscores(first));
  for (let i = 1; i < parts.length; i++) {
    const p = parts[i]!;
    const isLast = i === parts.length - 1;
    if (isLast && p.includes('.')) {
      const dot = p.indexOf('.');
      const whole = p.slice(0, dot);
      const frac = p.slice(dot + 1);
      if (!/^[0-5]?[0-9]$/.test(whole) || !/^[0-9_]*$/.test(frac)) return undefined;
      const fracNum = frac.length > 0 ? Number(`0.${stripUnderscores(frac)}`) : 0;
      total = total * 60 + Number(whole) + fracNum;
    } else {
      if (!/^[0-5]?[0-9]$/.test(p)) return undefined;
      total = total * 60 + Number(p);
    }
  }
  return sign * total;
}

function parseTimestamp(raw: string): Date | undefined {
  if (raw.length < 10 || raw.charCodeAt(4) !== 45) return undefined;
  const d = DATE_ONLY_RE.exec(raw);
  if (d) {
    const year = Number(d[1]);
    const month = Number(d[2]);
    const day = Number(d[3]);
    if (month < 1 || month > 12 || day < 1 || day > 31) return undefined;
    return new Date(Date.UTC(year, month - 1, day));
  }
  const t = TIMESTAMP_RE.exec(raw);
  if (!t) return undefined;
  const year = Number(t[1]);
  const month = Number(t[2]);
  const day = Number(t[3]);
  const hour = Number(t[4]);
  const minute = Number(t[5]);
  const second = Number(t[6]);
  if (month < 1 || month > 12 || day < 1 || day > 31 || hour > 24 || minute > 59 || second > 59) return undefined;
  const frac = t[7] ? Number(`0.${t[7]}`) * 1000 : 0;
  let tzOffsetMs = 0;
  const tz = t[8];
  if (tz && tz !== 'Z' && tz !== 'z') {
    const tzSign = tz.startsWith('-') ? -1 : 1;
    const colon = tz.indexOf(':');
    const tzH = Number(colon >= 0 ? tz.slice(1, colon) : tz.slice(1));
    const tzM = t[9] ? Number(t[9]) : 0;
    tzOffsetMs = tzSign * (tzH * 60 + tzM) * 60_000;
  }
  return new Date(Date.UTC(year, month - 1, day, hour, minute, second, Math.floor(frac)) - tzOffsetMs);
}

/** Parse an unquoted YAML scalar using js-yaml's default safe schema. */
export function parsePlainScalar(raw: string): unknown {
  if (raw === '' || raw === '~' || raw === 'null' || raw === 'Null' || raw === 'NULL') return null;
  if (raw === 'true' || raw === 'True' || raw === 'TRUE') return true;
  if (raw === 'false' || raw === 'False' || raw === 'FALSE') return false;
  if (raw === '.inf' || raw === '.Inf' || raw === '.INF' || raw === '+.inf' || raw === '+.Inf' || raw === '+.INF') return Infinity;
  if (raw === '-.inf' || raw === '-.Inf' || raw === '-.INF') return -Infinity;
  if (raw === '.nan' || raw === '.NaN' || raw === '.NAN') return NaN;

  const c0 = raw.charCodeAt(0);
  const mayBeNumericOrDate = (c0 >= 48 && c0 <= 57) || c0 === 43 || c0 === 45 || c0 === 46;
  if (!mayBeNumericOrDate) return raw;

  if (BIN_RE.test(raw)) {
    const neg = raw.startsWith('-');
    const digits = stripUnderscores(raw.slice(neg || raw.startsWith('+') ? 3 : 2));
    if (digits.length > 0) return (neg ? -1 : 1) * parseInt(digits, 2);
  }
  if (HEX_RE.test(raw)) {
    const neg = raw.startsWith('-');
    const digits = stripUnderscores(raw.slice(neg || raw.startsWith('+') ? 3 : 2));
    if (digits.length > 0) return (neg ? -1 : 1) * parseInt(digits, 16);
  }
  if (OCT_RE.test(raw)) {
    const neg = raw.startsWith('-');
    const digits = stripUnderscores(raw.slice(neg || raw.startsWith('+') ? 2 : 1));
    if (digits.length > 0) return (neg ? -1 : 1) * parseInt(digits, 8);
  }
  if (DEC_INT_RE.test(raw)) return Number(stripUnderscores(raw));
  if (DEC_FLOAT_RE.test(raw)) {
    const clean = stripUnderscores(raw);
    if (clean !== '.' && clean !== '+.' && clean !== '-.') {
      const n = Number(clean);
      if (!Number.isNaN(n)) return n;
    }
  }
  const sexa = parseSexagesimal(raw);
  if (sexa !== undefined) return sexa;
  const ts = parseTimestamp(raw);
  if (ts !== undefined) return ts;
  return raw;
}

const SIMPLE_ESCAPES: Record<string, string> = {
  '0': '\0', a: '\x07', b: '\b', t: '\t', '\t': '\t', n: '\n',
  v: '\v', f: '\f', r: '\r', e: '\x1b', ' ': ' ', '"': '"',
  '/': '/', '\\': '\\', N: '\u0085', _: '\u00a0', L: '\u2028', P: '\u2029',
};

function isHexDigit(code: number): boolean {
  return (code >= 48 && code <= 57) || (code >= 65 && code <= 70) || (code >= 97 && code <= 102);
}

function readHexEscape(src: string, pos: number, digits: number, line: number, col: number): string {
  if (pos + digits > src.length) throw new YamlSyntaxError('expected hexadecimal character', line, col);
  for (let i = 0; i < digits; i++) {
    if (!isHexDigit(src.charCodeAt(pos + i))) throw new YamlSyntaxError('expected hexadecimal character', line, col + i);
  }
  const cp = parseInt(src.slice(pos, pos + digits), 16);
  if (cp > 0x10ffff) throw new YamlSyntaxError('invalid unicode escape sequence', line, col);
  return String.fromCodePoint(cp);
}

function foldQuotedBreak(src: string, startPos: number, startLine: number): { text: string; pos: number; line: number; col: number } {
  let pos = startPos;
  let line = startLine;
  let col = 0;
  let breaks = 0;
  while (pos < src.length) {
    const ch = src[pos]!;
    if (ch === '\r') {
      pos++;
      if (src[pos] === '\n') pos++;
      breaks++;
      line++;
      col = 0;
    } else if (ch === '\n') {
      pos++;
      breaks++;
      line++;
      col = 0;
    } else if (ch === ' ' || ch === '\t') {
      pos++;
      col++;
    } else {
      break;
    }
  }
  return { text: breaks <= 1 ? ' ' : '\n'.repeat(breaks - 1), pos, line, col };
}

/** Parse a double-quoted YAML scalar starting at the opening `"`. */
export function parseDoubleQuoted(src: string, start: number, startLine: number, startCol: number): QuotedResult {
  let pos = start + 1;
  let line = startLine;
  let col = startCol + 1;
  let out = '';

  while (pos < src.length) {
    const ch = src[pos]!;
    if (ch === '"') {
      return { value: out, end: pos + 1, line, column: col + 1 };
    }
    if (ch === '\\') {
      pos++;
      col++;
      if (pos >= src.length) throw new YamlSyntaxError('unexpected end of the stream within a double quoted scalar', line, col);
      const esc = src[pos]!;
      if (esc === '\r' || esc === '\n') {
        if (esc === '\r' && src[pos + 1] === '\n') pos += 2;
        else pos++;
        line++;
        col = 0;
        while (pos < src.length && (src[pos] === ' ' || src[pos] === '\t')) { pos++; col++; }
        continue;
      }
      if (Object.hasOwn(SIMPLE_ESCAPES, esc)) {
        out += SIMPLE_ESCAPES[esc]!;
        pos++;
        col++;
      } else if (esc === 'x') {
        out += readHexEscape(src, pos + 1, 2, line, col);
        pos += 3;
        col += 3;
      } else if (esc === 'u') {
        out += readHexEscape(src, pos + 1, 4, line, col);
        pos += 5;
        col += 5;
      } else if (esc === 'U') {
        out += readHexEscape(src, pos + 1, 8, line, col);
        pos += 9;
        col += 9;
      } else {
        throw new YamlSyntaxError(`unknown escape sequence \\${esc}`, line, col);
      }
      continue;
    }
    if (ch === '\r' || ch === '\n') {
      let trim = out.length;
      while (trim > 0 && (out[trim - 1] === ' ' || out[trim - 1] === '\t')) trim--;
      if (trim !== out.length) out = out.slice(0, trim);
      const folded = foldQuotedBreak(src, pos, line);
      out += folded.text;
      pos = folded.pos;
      line = folded.line;
      col = folded.col;
      continue;
    }
    out += ch;
    pos++;
    col++;
  }
  throw new YamlSyntaxError('unexpected end of the stream within a double quoted scalar', line, col);
}

/** Parse a single-quoted YAML scalar starting at the opening `'`. */
export function parseSingleQuoted(src: string, start: number, startLine: number, startCol: number): QuotedResult {
  let pos = start + 1;
  let line = startLine;
  let col = startCol + 1;
  let out = '';

  while (pos < src.length) {
    const ch = src[pos]!;
    if (ch === '\'') {
      if (src[pos + 1] === '\'') {
        out += '\'';
        pos += 2;
        col += 2;
        continue;
      }
      return { value: out, end: pos + 1, line, column: col + 1 };
    }
    if (ch === '\r' || ch === '\n') {
      let trim = out.length;
      while (trim > 0 && (out[trim - 1] === ' ' || out[trim - 1] === '\t')) trim--;
      if (trim !== out.length) out = out.slice(0, trim);
      const folded = foldQuotedBreak(src, pos, line);
      out += folded.text;
      pos = folded.pos;
      line = folded.line;
      col = folded.col;
      continue;
    }
    out += ch;
    pos++;
    col++;
  }
  throw new YamlSyntaxError('unexpected end of the stream within a single quoted scalar', line, col);
}
