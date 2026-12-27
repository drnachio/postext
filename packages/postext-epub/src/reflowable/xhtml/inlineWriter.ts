// Inline items as the markup of a content document: links, page marks,
// tab rows and bidi isolates.

import type { FileModel, InlineItem, LinkTarget, TabItem } from '../model.js';
import { bridgeLinks, formatKey, idOf, linkKey, wrapFormat, xmlAttr, xmlText } from '../inline.js';
import type { Loc } from '../walk.js';
import { bidiLevels, hasStrong } from './bidi.js';
import { locHref, type SerializeContext } from './context.js';

/** Writes the running text of a content document. */
export class InlineWriter {
  private svgCount = 0;
  /** The direction the inline content written now is set in: the
   *  document's, or a block's that differs from it. */
  protected dir: 'ltr' | 'rtl';

  constructor(
    protected readonly ctx: SerializeContext,
    protected readonly file: FileModel,
  ) {
    this.dir = file.dir ?? 'ltr';
  }

  /** `write()` with the inline content in `dir` (when given). */
  protected within<T>(dir: 'ltr' | 'rtl' | undefined, write: () => T): T {
    if (!dir || dir === this.dir) return write();
    const saved = this.dir;
    this.dir = dir;
    try {
      return write();
    } finally {
      this.dir = saved;
    }
  }

  protected target(link: LinkTarget): string | undefined {
    const { book } = this.ctx;
    let loc: Loc | undefined;
    switch (link.kind) {
      case 'url':
        return link.href;
      case 'anchor': case 'cite': case 'gloss':
        loc = book.anchors.get(link.id);
        break;
      case 'resource':
        loc = book.resources.get(link.id);
        break;
      case 'note':
        loc = book.notes.get(`${link.doc}:${link.id}`);
        break;
      case 'page':
        loc = book.pages.get(link.bookIndex)?.loc;
        break;
    }
    return loc && loc.id ? locHref(loc, this.file) : undefined;
  }

  private openLink(link: LinkTarget): string | undefined {
    const href = this.target(link);
    if (href === undefined) return undefined;
    const h = xmlAttr(href);
    switch (link.kind) {
      case 'url':
        return `<a href="${h}">`;
      case 'note':
        return `<a epub:type="noteref" role="doc-noteref" class="pt-noteref" href="${h}"${link.first ? ` id="${idOf('fnref-', link.id)}"` : ''}>`;
      case 'cite': return `<a class="pt-cite" href="${h}">`;
      case 'gloss': return `<a class="pt-gls-ref" href="${h}">`;
      case 'page':
        return `<a class="pt-pageref" href="${h}">`;
      default:
        return `<a class="pt-ref" href="${h}">`;
    }
  }

  /** An SVG with ids of its own: formulas reuse MathJax's glyph ids
   *  (`MJX-…`), and a content document may hold each id once. */
  protected uniqueIds(markup: string): string {
    if (!markup.includes('<svg') || !/\sid="/.test(markup)) return markup;
    const suffix = `-s${++this.svgCount}`;
    const ids = new Set([...markup.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]!));
    return markup
      .replace(/(\sid=")([^"]+)"/g, (_, a: string, id: string) => `${a}${id}${suffix}"`)
      .replace(/((?:xlink:)?href="#)([^"]+)"/g, (whole, a: string, id: string) => (ids.has(id) ? `${a}${id}${suffix}"` : whole))
      .replace(/url\(#([^)]+)\)/g, (whole, id: string) => (ids.has(id) ? `url(#${id}${suffix})` : whole));
  }

  private pageMark(bookIndex: number): string {
    const page = this.ctx.book.pages.get(bookIndex);
    if (!page) return '';
    return `<span epub:type="pagebreak" role="doc-pagebreak" id="page-${bookIndex + 1}" aria-label="${xmlAttr(page.label)}"></span>`;
  }

  /** Inline items as markup. Runs set in the other direction than their
   *  paragraph (a Latin name in Arabic text, an Arabic quotation in
   *  English) are bidi isolates, `<span dir>`, nested as
   *  deep as their levels go, so a reading system orders them as the
   *  printed line did whatever its neighbours (#402). Runs with no letter
   *  in them (digits, punctuation) resolve the same without one and are
   *  left bare. */
  inline(items: InlineItem[]): string {
    if (items.some((i) => i.t === 'tab')) return this.tabbed(items);
    const base = this.dir === 'rtl' ? 1 : 0;
    const levels = bidiLevels(items, base);
    return levels ? this.nested(items, levels, base) : this.flat(items);
  }

  /**
   * Items holding tabs at their stops (#622). A reflowed page cannot keep
   * the stops: each line of the text that holds a tab (lines end at the
   * author's breaks, `<br/>`) is written as a flex row of the parts
   * between its tabs. An end, centre or decimal stop, or one with a
   * leader, is a filler that pushes the next part to the row's end, its
   * leader a dotted or solid border; a start stop keeps the part before it
   * at least as wide as in print, and the part after it takes the rest of
   * the row and wraps there.
   */
  private tabbed(items: InlineItem[]): string {
    const lines: InlineItem[][] = [[]];
    for (const item of items) {
      if (item.t === 'raw' && item.xhtml === '<br/>') lines.push([]);
      else lines[lines.length - 1]!.push(item);
    }
    let out = '';
    let prevRow = false;
    lines.forEach((line, k) => {
      const row = line.some((i) => i.t === 'tab');
      if (k > 0 && !row && !prevRow) out += '<br/>';
      prevRow = row;
      if (!row) {
        out += this.inline(line);
        return;
      }
      const parts: InlineItem[][] = [[]], tabs: TabItem[] = [];
      for (const item of line) {
        if (item.t === 'tab') { tabs.push(item); parts.push([]); }
        else parts[parts.length - 1]!.push(item);
      }
      out += `<span class="${!tabs.some((t) => t.fill) || (tabs.some((t) => !t.fill) && !tabs.some((t) => t.leader)) ? 'pt-tab-row pt-tab-cols' : 'pt-tab-row'}">`;
      const first = tabs[0]!;
      const leadingEnd = !first.fill && first.align === 'end' && first.atEm !== undefined &&
        parts[0]!.every(item => item.t === 'page' || item.t === 'anchor');
      if (leadingEnd) parts[1] = parts[0]!.concat(parts[1]!);
      parts.forEach((part, j) => {
        if (j === 0 && leadingEnd) return;
        const tab = tabs[j], prev = j > 0 ? tabs[j - 1] : undefined;
        const endCol = prev && !prev.fill && prev.align === 'end' && prev.atEm !== undefined;
        const extra = endCol ? ' pt-tab-end' : prev && !prev.fill && !tab?.fill ? ' pt-tab-rest' : '';
        // Only a leading end column starts at the row origin. Else the
        // preceding part already paid the distance to this field (#2525).
        let width = '';
        if (j === 1 && leadingEnd) {
          width = `min-width:${Math.round(first.atEm! * 100) / 100}em`;
        } else if (tab && !tab.fill && tab.minEm !== undefined) {
          const value = Math.round(Math.max(0, tab.minEm - 0.5) * 100) / 100;
          width = tab.align === 'end' ? `width:${value}em;min-width:0;overflow-wrap:anywhere`
            : `${extra === ' pt-tab-rest' ? 'max-width' : 'min-width'}:${value}em`;
        }
        out += `<span class="pt-tab-part${extra}"${width ? ` style="${width}"` : ''}>${this.inline(part)}</span>`;
        if (tab) {
          const leader = tab.leader ? ` pt-leader-${tab.leader === 'rule' ? 'rule' : 'dots'}` : '';
          out += `<span class="${tab.fill ? 'pt-tab-fill' : 'pt-tab-gap'}${leader}" aria-hidden="true"></span>`;
        }
      });
      out += '</span>';
    });
    return out;
  }

  private nested(items: InlineItem[], levels: readonly number[], base: number): string {
    // A run above `base` with no letter in it (the digits of `١٤٤٥` or of
    // a caption label) reads the same without an isolate: it stays with
    // its neighbours, whose formats and links then make one element.
    const lv = [...levels];
    for (let i = 0; i < lv.length;) {
      let j = i + 1;
      if (lv[i]! > base) {
        while (j < lv.length && lv[j]! > base) j++;
        if (!hasStrong(items.slice(i, j))) lv.fill(base, i, j);
      }
      i = j;
    }
    let out = '';
    let i = 0;
    while (i < items.length) {
      const above = lv[i]! > base;
      let j = i + 1;
      while (j < items.length && lv[j]! > base === above) j++;
      const run = items.slice(i, j);
      out += above
        ? `<span dir="${base % 2 === 0 ? 'rtl' : 'ltr'}">${this.nested(run, lv.slice(i, j), base + 1)}</span>`
        : this.flat(run);
      i = j;
    }
    return out;
  }

  private flat(items: InlineItem[]): string {
    // A tab never reaches here (see `tabbed`): one that did reads as a space.
    const inl = bridgeLinks(items.map((it): InlineItem => (it.t === 'tab' ? { t: 'text', text: ' ', fmt: {} } : it))) as Exclude<InlineItem, TabItem>[];
    let out = '';
    let i = 0;
    while (i < inl.length) {
      const item = inl[i]!;
      if (item.t === 'page') {
        out += this.pageMark(item.bookIndex);
        i++;
        continue;
      }
      if (item.t === 'anchor') {
        out += `<span id="${xmlAttr(item.id)}"></span>`;
        i++;
        continue;
      }
      // A run of items sharing one link.
      const key = linkKey(item.link);
      let j = i;
      let body = '';
      while (j < inl.length) {
        const it = inl[j]!;
        if (it.t === 'page' || it.t === 'anchor' || linkKey(it.link) !== key) break;
        if (it.t === 'raw') {
          body += this.uniqueIds(it.xhtml);
          j++;
          continue;
        }
        // Consecutive runs in one format are one element.
        let text = it.text;
        const fk = formatKey(it.fmt);
        let k = j + 1;
        while (k < inl.length) {
          const nx = inl[k]!;
          if (nx.t !== 'text' || linkKey(nx.link) !== key || formatKey(nx.fmt) !== fk) break;
          text += nx.text;
          k++;
        }
        body += wrapFormat(xmlText(text), it.fmt);
        j = k;
      }
      const open = item.link ? this.openLink(item.link) : undefined;
      out += open ? `${open}${body}</a>` : body;
      i = j;
    }
    return out;
  }

  protected dirAttr(dir: 'ltr' | 'rtl' | undefined): string {
    return dir ? ` dir="${dir}"` : '';
  }

  protected classAttr(cls: readonly (string | false | undefined)[] | undefined): string {
    const list = (cls ?? []).filter(Boolean);
    return list.length > 0 ? ` class="${list.join(' ')}"` : '';
  }
}
