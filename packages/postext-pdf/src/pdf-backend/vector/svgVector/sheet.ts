// SVG style sheets of class rules, applied before the walk (#1928).
//
// Illustrator's "style elements" export writes its paints and clips as
// `.st0 { fill: #1d1d1b; }` rules in a `<style>` inside `<defs>`. Those rules
// are folded into each element's attributes, so the walk reads them like
// presentation attributes: a rule beats an attribute, the element's `style`
// attribute beats a rule (it is read after the attributes), and of two rules
// the later one wins (class selectors all weigh the same). A sheet with
// anything else — another selector, an at-rule other than `@font-face`, a
// nested block, an unknown property — bails out, so the figure takes the
// raster fallback, wherever in the document the `<style>` sits.

import { unsupported } from './geometry.js';
import { parseDeclarations } from './style.js';
import { localName, type XmlEl } from './xml.js';

interface ClassRule {
  classes: string[];
  decls: [string, string][];
}

const CLASS_SELECTOR = /^\.(-?[_a-zA-Z][\w-]*)$/;

function parseSheet(css: string): ClassRule[] {
  const text = css.replace(/<!\[CDATA\[|\]\]>/g, '').replace(/\/\*[\s\S]*?\*\//g, '');
  // Whatever lies outside the rule blocks must be blank: no nesting, no
  // statement at-rules (`@import`).
  if (text.replace(/[^{}]*\{[^{}]*\}/g, '').trim() !== '') unsupported('style sheet');
  const rules: ClassRule[] = [];
  for (const m of text.matchAll(/([^{}]*)\{([^{}]*)\}/g)) {
    const prelude = m[1]!.trim();
    // Faces an author embedded (#630) change no geometry.
    if (/^@font-face$/i.test(prelude)) continue;
    const classes = prelude.split(',').map((s) => {
      const c = CLASS_SELECTOR.exec(s.trim());
      return c ? c[1]! : unsupported(`style sheet selector ${s.trim()}`);
    });
    rules.push({ classes, decls: parseDeclarations(m[2]!) });
  }
  return rules;
}

function collectSheets(el: XmlEl, out: XmlEl[]): void {
  for (const child of el.children) {
    const { local, foreign } = localName(child.name);
    if (foreign) continue;
    if (local === 'style') out.push(child);
    else collectSheets(child, out);
  }
}

function applyRules(el: XmlEl, rules: ClassRule[]): void {
  const cls = el.attrs['class'];
  if (cls) {
    const own = new Set(cls.trim().split(/\s+/));
    for (const rule of rules) {
      if (!rule.classes.some((c) => own.has(c))) continue;
      for (const [name, value] of rule.decls) el.attrs[name] = value;
    }
  }
  for (const child of el.children) applyRules(child, rules);
}

function dropSheets(el: XmlEl): void {
  const isSheet = (c: XmlEl | string) => typeof c !== 'string' && !localName(c.name).foreign && localName(c.name).local === 'style';
  el.children = el.children.filter((c) => !isSheet(c));
  el.content = el.content.filter((c) => !isSheet(c));
  for (const child of el.children) dropSheets(child);
}

/** Fold the class rules of every `<style>` under `root` into the attributes
 *  of the elements they select, then take the sheets out of the tree. */
export function applyStyleSheets(root: XmlEl): void {
  const sheets: XmlEl[] = [];
  collectSheets(root, sheets);
  if (sheets.length === 0) return;
  const rules = sheets.flatMap((s) => parseSheet(s.content.filter((c): c is string => typeof c === 'string').join('')));
  if (rules.length > 0) applyRules(root, rules);
  dropSheets(root);
}
