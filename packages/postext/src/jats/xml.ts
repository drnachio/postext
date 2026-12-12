// Writing XML by hand: escaping, elements, and identifiers that are valid
// NCNames and unique in the document.

/** Characters XML 1.0 does not allow, even escaped. */
const INVALID = /[\u0000-\u0008\u000B\u000C\u000E-\u001F\uFFFE\uFFFF]/g;

/** Text content. */
export const esc = (s: string): string =>
  s.replace(INVALID, '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

/** An attribute value (in double quotes). */
export const attr = (s: string): string => esc(s).replace(/"/g, '&quot;').replace(/\n/g, '&#10;');

export type Attrs = Record<string, string | number | undefined | null | false>;

/** ` a="1" b="2"`, leaving out the unset ones. */
export function attrs(a: Attrs | undefined): string {
  if (!a) return '';
  let out = '';
  for (const [k, v] of Object.entries(a)) {
    if (v === undefined || v === null || v === false) continue;
    out += ` ${k}="${attr(String(v))}"`;
  }
  return out;
}

/** An element; `content` is markup already escaped. Empty content writes
 *  `<name/>`. */
export function el(name: string, a?: Attrs, content = ''): string {
  return content === '' ? `<${name}${attrs(a)}/>` : `<${name}${attrs(a)}>${content}</${name}>`;
}

/** An element holding text, or nothing when the text is empty. */
export function textEl(name: string, text: string | undefined, a?: Attrs): string {
  return text ? el(name, a, esc(text)) : '';
}

/** Identifiers of the document: each one a valid NCName, never given
 *  twice. The same source id always gets the same XML id. */
export class IdRegistry {
  private readonly used = new Set<string>();
  private readonly bySource = new Map<string, string>();

  /** The XML id for `source` in `space` (`fig`, `sec`…): its characters
   *  made NCName-safe, numbered when the name is taken. */
  for(space: string, source: string): string {
    const key = `${space}\u0000${source}`;
    const known = this.bySource.get(key);
    if (known) return known;
    const id = this.fresh(ncname(source, space));
    this.bySource.set(key, id);
    return id;
  }

  /** The id given to `source` in `space`, if any. */
  get(space: string, source: string): string | undefined {
    return this.bySource.get(`${space}\u0000${source}`);
  }

  /** A new id from `base` (`base`, `base-2`, `base-3`…). */
  fresh(base: string): string {
    let id = ncname(base, 'id');
    for (let n = 2; this.used.has(id); n++) id = `${ncname(base, 'id')}-${n}`;
    this.used.add(id);
    return id;
  }
}

/** `text` as an NCName: letters, digits, `-`, `_` and `.`, starting with a
 *  letter or `_` (else prefixed with `prefix-`). */
export function ncname(text: string, prefix: string): string {
  let s = text.normalize('NFKD').replace(/[̀-ͯ]/g, '').replace(/[^A-Za-z0-9._-]+/g, '-');
  let a = 0;
  let b = s.length;
  while (a < b && s[a] === '-') a++;
  while (b > a && s[b - 1] === '-') b--;
  s = s.slice(a, b);
  if (!s) return prefix;
  if (!/^[A-Za-z_]/.test(s)) s = `${prefix}-${s}`;
  return s;
}
