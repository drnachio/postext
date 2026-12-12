// Rules a JATS file is checked against besides its DTD (#1964): what any
// reader needs (alternative text, structured references, MathML beside
// TeX, ids that resolve) and a subset of the rules of PubMed Central's
// Style Checker and of SciELO PS. Read from the XML, so a file written
// elsewhere is checked the same way.

import type { JatsProfile, JatsWarning } from '../types.js';
import { all, child, parseXml, pathOf, text, type XmlElement } from './dom.js';

const PMC_GRAPHIC = /\.(tiff?|jpe?g|png|eps|gif)$/i;

/** Problems in `xml` for `profile` (`none`: the general rules only). */
export function jatsChecks(xml: string, profile: JatsProfile = 'none'): JatsWarning[] {
  const out: JatsWarning[] = [];
  let root: XmlElement;
  try {
    root = parseXml(xml);
  } catch (e) {
    return [{ code: 'xmlInvalid', message: `The XML is not well formed: ${(e as Error).message}` }];
  }
  generalRules(root, out);
  if (profile === 'pmc') pmcRules(root, out);
  if (profile === 'scielo') scieloRules(root, out);
  return out;
}

function generalRules(root: XmlElement, out: JatsWarning[]): void {
  const ids = new Map<string, XmlElement>();
  const walk = (e: XmlElement) => {
    const id = e.attrs.id;
    if (id !== undefined) {
      if (ids.has(id)) out.push({ code: 'xmlInvalid', message: `The id "${id}" is given twice`, path: pathOf(e) });
      else ids.set(id, e);
    }
    for (const c of e.children) if (typeof c !== 'string') walk(c);
  };
  walk(root);
  for (const x of all(root, 'xref')) {
    for (const rid of (x.attrs.rid ?? '').split(/\s+/).filter(Boolean)) {
      if (!ids.has(rid)) out.push({ code: 'xmlInvalid', message: `A cross-reference points to "${rid}", which no element bears`, path: pathOf(x) });
    }
  }
  for (const g of all(root, 'graphic')) {
    const fig = g.parent?.name === 'fig' ? g.parent : undefined;
    if (!child(g, 'alt-text') && !(fig && child(fig, 'alt-text'))) {
      out.push({ code: 'missingAltText', message: `A graphic (${g.attrs['xlink:href'] ?? 'no file'}) has no alt-text`, path: pathOf(fig ?? g) });
    }
  }
  const texOnly = [...all(root, 'inline-formula'), ...all(root, 'disp-formula')].filter((f) => all(f, 'tex-math').length && !all(f, 'mml:math').length);
  if (texOnly.length) out.push({ code: 'mathTexOnly', message: `${texOnly.length} formula${texOnly.length === 1 ? ' is' : 's are'} written as TeX only, without MathML`, path: pathOf(texOnly[0]!) });
  for (const ref of all(root, 'ref')) {
    if (!child(ref, 'element-citation') && !child(ref, 'nlm-citation')) {
      out.push({ code: 'referenceUnstructured', message: `The reference "${ref.attrs.id ?? ''}" has no element-citation`, path: pathOf(ref) });
    }
  }
}

function pmcRules(root: XmlElement, out: JatsWarning[]): void {
  const rule = (message: string, e?: XmlElement) => out.push({ code: 'pmcRule', message, ...(e ? { path: pathOf(e) } : {}) });
  const meta = all(root, 'article-meta')[0];
  if (!root.attrs['article-type']) rule('The article has no @article-type', root);
  if (!meta || !all(meta, 'pub-date').length) rule('article-meta needs at least one pub-date', meta);
  if (!meta || !all(meta, 'license').length) rule('article-meta/permissions needs a license', meta);
  if (!meta || !all(meta, 'article-id').some((a) => a.attrs['pub-id-type'] === 'doi')) rule('The article has no DOI (article-id pub-id-type="doi")', meta);
  for (const g of all(root, 'graphic')) {
    const href = g.attrs['xlink:href'] ?? '';
    if (!PMC_GRAPHIC.test(href)) rule(`The graphic "${href}" is not a TIFF, JPEG, PNG or EPS file`, g);
  }
  for (const aff of meta ? all(meta, 'aff') : []) if (!child(aff, 'country')) rule(`The affiliation "${aff.attrs.id ?? text(aff).slice(0, 40)}" has no country`, aff);
  for (const c of meta ? all(meta, 'contrib') : []) {
    const name = child(c, 'name');
    if (!child(c, 'collab') && !(name && child(name, 'given-names') && child(name, 'surname'))) rule('A contributor needs a surname and given names, or a collab', c);
  }
  const journal = all(root, 'journal-meta')[0];
  if (!journal || !all(journal, 'issn').length) rule('journal-meta needs an issn', journal ?? root);
}

function scieloRules(root: XmlElement, out: JatsWarning[]): void {
  const rule = (message: string, e?: XmlElement) => out.push({ code: 'scieloRule', message, ...(e ? { path: pathOf(e) } : {}) });
  for (const aff of all(root, 'aff')) {
    const kinds = all(aff, 'institution').map((i) => i.attrs['content-type']);
    if (!kinds.includes('original')) rule('An affiliation needs institution content-type="original" (the affiliation as printed)', aff);
    if (!kinds.includes('orgname')) rule('An affiliation needs institution content-type="orgname"', aff);
    const c = child(aff, 'country');
    if (!c?.attrs.country) rule('An affiliation needs a country with its ISO code (country/@country)', aff);
  }
  for (const ref of all(root, 'ref')) {
    if (!child(ref, 'mixed-citation') || !child(ref, 'element-citation')) rule(`The reference "${ref.attrs.id ?? ''}" needs both mixed-citation and element-citation`, ref);
  }
}
