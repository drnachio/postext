/**
 * A tagged PDF read the way assistive technology reads it (postext #2412):
 * the structure tree walked in order, each marked-content sequence it
 * points at decoded from the page's content stream, glyph by glyph through
 * its font's `/ToUnicode` map, an `/ActualText` span standing for the
 * glyphs it covers. A right-to-left show (its glyphs in visual order, as
 * every right-to-left PDF paints them) is turned back to logical order by
 * the bidi algorithm, as pdf.js, Acrobat and the screen readers on top of
 * them do; nothing else is reordered, so a run tagged or painted out of
 * order reads out of order here too.
 *
 * No other reader is involved: the suite asserts the same text with or
 * without Poppler and veraPDF on the machine.
 */
import { PDFArray, PDFDict, PDFDocument, PDFHexString, PDFName, PDFNumber, PDFRawStream, PDFRef, PDFString, decodePDFRawStream, type PDFObject } from 'pdf-lib';
import { lineLevels, resolveParagraph, visualOrder } from 'postext';

/** What one marked-content sequence holds, in content-stream order. */
export interface Show {
  /** The characters as stored: a glyph show's in visual order, a span's
   *  `/ActualText` as written. */
  text: string;
  /** `actual`: an `/ActualText` span; `glyphs`: a `Tj`/`TJ` read through `/ToUnicode`. */
  kind: 'glyphs' | 'actual';
  /** The baseline it is shown on (the text matrix's y, pt): a change is a new line. */
  y: number;
}

/** A structure element as read: its type, `/Lang`, table `/Scope`, kids. */
export interface ReadElem {
  type: string;
  lang?: string;
  scope?: string;
  kids: Array<ReadElem | { mcid: number; page: number; shows: Show[] }>;
}

/** A piece of text as a reader speaks it: its language (inherited down the tree) and the element types above it. */
export interface Spoken {
  show: Show;
  lang: string | undefined;
  path: string[];
}

/** A right-to-left letter (not a digit or a mark: those take the direction of the text around them). */
const RTL = /(?=\p{L})[\p{Script=Arabic}\p{Script=Hebrew}]/u;
const LTR = /(?=\p{L})\p{Script=Latin}/u;
const utf16 = (hex: string): string => String.fromCharCode(...(hex.match(/.{4}/g) ?? []).map((h) => parseInt(h, 16)));

type Token = { t: 'num'; v: number } | { t: 'name'; v: string } | { t: 'hex'; v: string } | { t: 'arr'; v: Token[] } | { t: 'dict'; v: string } | { t: 'op'; v: string } | { t: 'str' };

function tokenize(src: string): Token[] {
  let p = 0;
  const n = src.length;
  const ws = (c: string) => c === ' ' || c === '\n' || c === '\r' || c === '\t' || c === '\f' || c === '\0';
  const delim = (c: string) => ws(c) || '[]<>()/{}%'.includes(c);
  const read = (): Token | undefined => {
    while (p < n && ws(src[p]!)) p++;
    if (p >= n) return undefined;
    const c = src[p]!;
    if (c === '%') {
      while (p < n && src[p] !== '\n') p++;
      return read();
    }
    if (c === '[') {
      p++;
      const v: Token[] = [];
      for (;;) {
        while (p < n && ws(src[p]!)) p++;
        if (src[p] === ']' || p >= n) {
          p++;
          return { t: 'arr', v };
        }
        const tok = read();
        if (tok) v.push(tok);
      }
    }
    if (src.startsWith('<<', p)) {
      let depth = 0;
      const start = p;
      while (p < n) {
        if (src.startsWith('<<', p)) {
          depth++;
          p += 2;
        } else if (src.startsWith('>>', p)) {
          depth--;
          p += 2;
          if (depth === 0) break;
        } else p++;
      }
      return { t: 'dict', v: src.slice(start, p) };
    }
    if (c === '<') {
      const end = src.indexOf('>', p);
      const v = src.slice(p + 1, end).replace(/\s/g, '');
      p = end + 1;
      return { t: 'hex', v };
    }
    if (c === '(') {
      let depth = 0;
      while (p < n) {
        const ch = src[p++]!;
        if (ch === '\\') p++;
        else if (ch === '(') depth++;
        else if (ch === ')' && --depth === 0) break;
      }
      return { t: 'str' };
    }
    if (c === '/') {
      const start = ++p;
      while (p < n && !delim(src[p]!)) p++;
      return { t: 'name', v: src.slice(start, p) };
    }
    const start = p;
    while (p < n && !delim(src[p]!)) p++;
    if (p === start) p++;
    const word = src.slice(start, p);
    return /^[+-]?(\d+\.?\d*|\.\d+)$/.test(word) ? { t: 'num', v: Number(word) } : { t: 'op', v: word };
  };
  const out: Token[] = [];
  for (let tok = read(); tok; tok = read()) out.push(tok);
  return out;
}

const latin1 = (s: PDFRawStream) => new TextDecoder('latin1').decode(decodePDFRawStream(s).decode());

/** A `/ToUnicode` CMap: glyph code (hex, lower case) → text. `bfchar` and both forms of `bfrange`. */
function parseCMap(text: string): Map<string, string> {
  const map = new Map<string, string>();
  for (const block of text.matchAll(/beginbfchar([\s\S]*?)endbfchar/g)) {
    for (const m of block[1]!.matchAll(/<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]*)>/g)) map.set(m[1]!.toLowerCase(), utf16(m[2]!));
  }
  for (const block of text.matchAll(/beginbfrange([\s\S]*?)endbfrange/g)) {
    for (const m of block[1]!.matchAll(/<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>\s*(<[0-9A-Fa-f]*>|\[[^\]]*\])/g)) {
      const lo = parseInt(m[1]!, 16);
      const hi = parseInt(m[2]!, 16);
      const width = m[1]!.length;
      const list = m[3]!.startsWith('[') ? [...m[3]!.matchAll(/<([0-9A-Fa-f]*)>/g)].map((x) => utf16(x[1]!)) : undefined;
      const first = list ? '' : m[3]!.slice(1, -1);
      for (let code = lo; code <= hi; code++) {
        const key = code.toString(16).padStart(width, '0');
        if (list) map.set(key, list[code - lo] ?? '');
        else {
          const base = utf16(first);
          map.set(key, base.slice(0, -1) + String.fromCharCode(base.charCodeAt(base.length - 1) + code - lo));
        }
      }
    }
  }
  return map;
}

function pageFonts(pdf: PDFDocument, index: number): Map<string, Map<string, string>> {
  const out = new Map<string, Map<string, string>>();
  const fonts = pdf.getPage(index).node.Resources()?.lookupMaybe(PDFName.of('Font'), PDFDict);
  for (const [name, ref] of fonts?.entries() ?? []) {
    const cmap = pdf.context.lookup(pdf.context.lookup(ref, PDFDict).get(PDFName.of('ToUnicode')));
    out.set(name.decodeText(), cmap instanceof PDFRawStream ? parseCMap(latin1(cmap)) : new Map());
  }
  return out;
}

function pageContent(pdf: PDFDocument, index: number): string {
  const contents = pdf.getPage(index).node.Contents();
  const refs = contents instanceof PDFArray ? contents.asArray() : contents ? [contents] : [];
  return refs.map((ref) => {
    const s = ref instanceof PDFRawStream ? ref : pdf.context.lookup(ref);
    return s instanceof PDFRawStream ? latin1(s) : '';
  }).join('\n');
}

/** Every marked-content sequence of a page with an MCID: what it shows. */
export function readMarkedContent(pdf: PDFDocument, index: number): Map<number, Show[]> {
  const fonts = pageFonts(pdf, index);
  const out = new Map<number, Show[]>();
  let font: Map<string, string> | undefined;
  let codeWidth = 4;
  let y = 0;
  // The marked-content stack: the MCID a sequence carries, and whether it
  // is an `/ActualText` span (whose glyphs are not read).
  const stack: Array<{ mcid?: number; actual: boolean }> = [];
  const current = () => [...stack].reverse().find((e) => e.mcid !== undefined)?.mcid;
  const push = (show: Show) => {
    const mcid = current();
    if (mcid === undefined) return;
    if (!out.has(mcid)) out.set(mcid, []);
    out.get(mcid)!.push(show);
  };
  const decode = (hex: string) => {
    let text = '';
    for (let i = 0; i < hex.length; i += codeWidth) text += font?.get(hex.slice(i, i + codeWidth).toLowerCase()) ?? '';
    return text;
  };
  const operands: Token[] = [];
  for (const tok of tokenize(pageContent(pdf, index))) {
    if (tok.t !== 'op') {
      operands.push(tok);
      continue;
    }
    const op = tok.v;
    const num = (i: number) => {
      const t = operands[operands.length - i];
      return t?.t === 'num' ? t.v : 0;
    };
    if (op === 'BT') y = 0;
    else if (op === 'Tm') y = num(1);
    else if (op === 'Td' || op === 'TD') y += num(1);
    else if (op === 'Tf') {
      const name = operands[operands.length - 2];
      font = name?.t === 'name' ? fonts.get(name.v) : undefined;
      codeWidth = 4;
    } else if (op === 'BDC' || op === 'BMC') {
      const props = operands[operands.length - 1];
      const dict = props?.t === 'dict' ? props.v : '';
      const mcid = /\/MCID\s+(\d+)/.exec(dict);
      const actual = /\/ActualText\s*<(?:FEFF|feff)([0-9A-Fa-f]*)>/.exec(dict);
      const inActual = stack.some((e) => e.actual);
      if (actual && !inActual) push({ text: utf16(actual[1]!), kind: 'actual', y });
      stack.push({ ...(mcid ? { mcid: Number(mcid[1]) } : {}), actual: !!actual || /\/ActualText\s*\(/.test(dict) });
    } else if (op === 'EMC') stack.pop();
    else if ((op === 'Tj' || op === "'" || op === '"' || op === 'TJ') && !stack.some((e) => e.actual)) {
      const arg = operands[operands.length - 1];
      if (arg?.t === 'hex') push({ text: decode(arg.v), kind: 'glyphs', y });
      else if (arg?.t === 'arr') {
        const text = arg.v.map((item) => (item.t === 'hex' ? decode(item.v) : '')).join('');
        push({ text, kind: 'glyphs', y });
      }
    }
    operands.length = 0;
  }
  return out;
}

/** A glyph show of a right-to-left word back in logical order: its
 *  characters (stored in visual order, a vowel mark before its letter as
 *  HarfBuzz turns a cluster around) reordered by the bidi algorithm, so
 *  digits inside keep their own order. A span's text is logical already. */
export function logical(show: Show): string {
  if (show.kind === 'actual' || !RTL.test(show.text)) return show.text;
  const chars = [...show.text];
  const levels = lineLevels(resolveParagraph(show.text, 'rtl'));
  const charLevels: number[] = [];
  let at = 0;
  for (const c of chars) {
    charLevels.push(levels[at] ?? 1);
    at += c.length;
  }
  return visualOrder(charLevels).map((i) => chars[i]).join('');
}

function attr(dict: PDFDict, pdf: PDFDocument, key: string): string | undefined {
  const a = dict.get(PDFName.of('A'));
  const list = a instanceof PDFArray ? a.asArray() : a ? [a] : [];
  for (const item of list) {
    const d = item instanceof PDFRef ? pdf.context.lookup(item) : item;
    const v = d instanceof PDFDict ? d.get(PDFName.of(key)) : undefined;
    if (v instanceof PDFName) return v.decodeText();
  }
  return undefined;
}

function text(obj: PDFObject | undefined): string | undefined {
  return obj instanceof PDFString || obj instanceof PDFHexString ? obj.decodeText() : undefined;
}

/** The structure tree, depth first, with the marked content each element points at. */
export function readStructTree(pdf: PDFDocument): ReadElem {
  const pages = new Map(pdf.getPages().map((p, i) => [p.ref.toString(), i]));
  const content = new Map<number, Map<number, Show[]>>();
  const shows = (page: number, mcid: number) => {
    if (!content.has(page)) content.set(page, readMarkedContent(pdf, page));
    return content.get(page)!.get(mcid) ?? [];
  };
  const visit = (dict: PDFDict, pg?: number): ReadElem => {
    const s = dict.get(PDFName.of('S'));
    const pgRef = dict.get(PDFName.of('Pg'));
    const page = pgRef instanceof PDFRef ? pages.get(pgRef.toString()) : pg;
    const lang = text(dict.get(PDFName.of('Lang')));
    const scope = attr(dict, pdf, 'Scope');
    const elem: ReadElem = { type: s instanceof PDFName ? s.decodeText() : 'StructTreeRoot', ...(lang ? { lang } : {}), ...(scope ? { scope } : {}), kids: [] };
    const k = dict.get(PDFName.of('K'));
    for (const kid of k instanceof PDFArray ? k.asArray() : k ? [k] : []) {
      if (kid instanceof PDFNumber && page !== undefined) elem.kids.push({ mcid: kid.asNumber(), page, shows: shows(page, kid.asNumber()) });
      const d = kid instanceof PDFRef ? pdf.context.lookup(kid) : kid;
      if (!(d instanceof PDFDict)) continue;
      const type = d.get(PDFName.of('Type'));
      if (type === PDFName.of('MCR')) {
        const mcrPg = d.get(PDFName.of('Pg'));
        const p = mcrPg instanceof PDFRef ? pages.get(mcrPg.toString()) : page;
        const mcid = (d.get(PDFName.of('MCID')) as PDFNumber).asNumber();
        if (p !== undefined) elem.kids.push({ mcid, page: p, shows: shows(p, mcid) });
      } else if (type !== PDFName.of('OBJR')) elem.kids.push(visit(d, page));
    }
    return elem;
  };
  return visit(pdf.catalog.lookup(PDFName.of('StructTreeRoot'), PDFDict));
}

/** The shows of `elem`, in reading order, each with its language and the element types above it. */
export function spoken(elem: ReadElem, lang?: string, path: string[] = []): Spoken[] {
  const here = elem.lang ?? lang;
  const at = [...path, elem.type];
  return elem.kids.flatMap((kid) => ('mcid' in kid ? kid.shows.map((show) => ({ show, lang: here, path: at })) : spoken(kid, here, at)));
}

/**
 * Shows read aloud: a new baseline is a line break (`\n`); a word is the
 * shows between two spaces on one line (a show holding a space stands
 * alone). A right-to-left word painted in
 * several shows (a vocalised cluster under a span of its own, the
 * tatweels of kashida justification) has them in visual order, left to
 * right, as a reader finds them by position: they are taken right to left,
 * each glyph show turned back to logical order ({@link logical}). Words
 * themselves are taken in the order the content stream has them, which
 * the writer keeps logical: a run painted or tagged out of order reads out
 * of order.
 */
export function readShows(pieces: Spoken[]): string {
  let out = '';
  let word: Show[] = [];
  let y: number | undefined;
  const flush = () => {
    const rtl = word.some((s) => RTL.test(s.text)) && !word.some((s) => LTR.test(s.text));
    out += (rtl ? [...word].reverse().map(logical) : word.map((s) => s.text)).join('');
    word = [];
  };
  for (const { show } of pieces) {
    if (y !== undefined && Math.abs(show.y - y) > 0.5) {
      flush();
      if (!out.endsWith(' ')) out += '\n';
    }
    y = show.y;
    if (show.kind === 'glyphs' && /\s/.test(show.text)) {
      // A show holding a space is a run of words of its own (a caption's
      // label shaped whole): read by itself.
      flush();
      out += logical(show);
    } else word.push(show);
  }
  flush();
  return out;
}

/** The text of `elem` as read aloud. */
export const readAloud = (elem: ReadElem): string => readShows(spoken(elem));

/** Every element of a type, depth first. */
export function elementsOf(elem: ReadElem, type: string): ReadElem[] {
  const own = elem.type === type ? [elem] : [];
  return [...own, ...elem.kids.flatMap((k) => ('mcid' in k ? [] : elementsOf(k, type)))];
}

/** Every glyph show and span of the tree, for the checks that look at shows themselves. */
export function allShows(elem: ReadElem): Show[] {
  return elem.kids.flatMap((k) => ('mcid' in k ? k.shows : allShows(k)));
}
