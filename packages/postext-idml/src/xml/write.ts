// Writing XML: escaping, numbers and attributes as InDesign writes them.

/** Text escaped for an element body. */
export function escapeXml(s: string): string {
  const len = s.length;
  let out = '';
  let last = 0;
  for (let i = 0; i < len; i++) {
    const c = s.charCodeAt(i);
    if ((c >= 32 && c !== 38 && c !== 60 && c !== 62 && c < 0xfffe) || c === 9 || c === 10 || c === 13) continue;
    if (i > last) out += s.slice(last, i);
    if (c === 38) out += '&amp;';
    else if (c === 60) out += '&lt;';
    else if (c === 62) out += '&gt;';
    // Else: characters XML 1.0 does not allow (C0 controls bar tab, LF, CR, U+FFFE/U+FFFF) are dropped.
    last = i + 1;
  }
  if (last === 0) return s;
  return last < len ? out + s.slice(last) : out;
}

/** Text escaped for a double-quoted attribute value. */
export function escapeAttr(s: string): string {
  const len = s.length;
  let out = '';
  let last = 0;
  for (let i = 0; i < len; i++) {
    const c = s.charCodeAt(i);
    if (c >= 32 && c !== 34 && c !== 38 && c !== 60 && c !== 62 && c < 0xfffe) continue;
    if (i > last) out += s.slice(last, i);
    if (c === 38) out += '&amp;';
    else if (c === 60) out += '&lt;';
    else if (c === 62) out += '&gt;';
    else if (c === 34) out += '&quot;';
    else if (c === 9) out += '&#x9;';
    else if (c === 10) out += '&#xA;';
    else if (c === 13) out += '&#xD;';
    last = i + 1;
  }
  if (last === 0) return s;
  return last < len ? out + s.slice(last) : out;
}

/** A number as IDML writes it: up to four decimals, no trailing zeros. */
export function num(n: number): string {
  if (!Number.isFinite(n)) return '0';
  const r = Math.round(n * 10000) / 10000;
  return Object.is(r, -0) ? '0' : String(r);
}

export const attr = (name: string, value: string | number | boolean | undefined): string => {
  if (value === undefined) return '';
  if (typeof value === 'number') return ` ${name}="${num(value)}"`;
  if (typeof value === 'boolean') return ` ${name}="${value ? 'true' : 'false'}"`;
  return ` ${name}="${escapeAttr(value)}"`;
};

export const XML_HEAD = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n';
