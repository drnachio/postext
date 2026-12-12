// What the head of the JATS tab's rendered view reads from the XML
// (#2006), as PubMed Central's article page lays it out: the journal line,
// the title, the authors with their affiliations' numbers, the
// affiliations, the abstract and the keywords. A BITS book gives its book
// title and contributors the same way.

import type { XmlElement } from 'postext/jats';

export const kids = (e: XmlElement): XmlElement[] => e.children.filter((c): c is XmlElement => typeof c !== 'string');
export const child = (e: XmlElement | undefined, name: string): XmlElement | undefined => (e ? kids(e).find((c) => c.name === name) : undefined);
export const allOf = (e: XmlElement, name: string): XmlElement[] => kids(e).flatMap((c) => [...(c.name === name ? [c] : []), ...allOf(c, name)]);
export const textOf = (e: XmlElement | undefined): string => (e ? e.children.map((c) => (typeof c === 'string' ? c : textOf(c))).join('') : '');
const clean = (s: string): string => s.replace(/\s+/g, ' ').trim();

export interface MetaAuthor {
  name: string;
  /** The affiliations' numbers (1-based, in the list's order). */
  affs: number[];
  orcid?: string;
  corresponding: boolean;
}

export interface ArticleMeta {
  /** `article` or `book`. */
  kind: string;
  journal?: string;
  /** "12(3): 181–190" and the like. */
  citation?: string;
  doi?: string;
  /** The title element, its inline markup kept. */
  title?: XmlElement;
  subtitle?: XmlElement;
  authors: MetaAuthor[];
  affiliations: { id: string; text: string }[];
  abstracts: XmlElement[];
  keywords: string[];
}

function personName(c: XmlElement): string {
  const collab = child(c, 'collab');
  if (collab) return clean(textOf(collab));
  const name = child(c, 'name') ?? child(c, 'string-name');
  if (!name) return clean(textOf(c));
  const given = textOf(child(name, 'given-names'));
  const surname = textOf(child(name, 'surname'));
  const suffix = textOf(child(name, 'suffix'));
  return clean([given, surname, suffix].filter(Boolean).join(' ')) || clean(textOf(name));
}

/** The affiliation as one line: its parts, without its label or its
 *  institution's identifier. */
function affText(aff: XmlElement): string {
  const original = allOf(aff, 'institution').find((p) => p.attrs['content-type'] === 'original');
  if (original) return clean(textOf(original));
  const flat = (e: XmlElement): string => e.children.map((c) => {
    if (typeof c === 'string') return c;
    if (c.name === 'label' || c.name === 'institution-id') return '';
    if (c.name === 'institution-wrap') return kids(c).filter((k) => k.name === 'institution').map((k) => clean(textOf(k))).join(', ');
    return flat(c);
  }).join('');
  return clean(flat(aff)).replace(/\s+,/g, ',').replace(/^,\s*|,\s*$/g, '');
}

/** The head of the rendered view. */
export function articleMeta(root: XmlElement): ArticleMeta {
  const book = root.name === 'book';
  const meta = book ? child(root, 'book-meta') : allOf(root, 'article-meta')[0];
  const titleGroup = book ? child(meta, 'book-title-group') : child(meta, 'title-group');
  const title = child(titleGroup, book ? 'book-title' : 'article-title');
  const subtitle = child(titleGroup, 'subtitle');
  const affEls = meta ? allOf(meta, 'aff') : [];
  const affiliations = affEls.map((a, i) => ({ id: a.attrs.id ?? `aff${i + 1}`, text: affText(a) }));
  const affIndex = new Map(affiliations.map((a, i) => [a.id, i + 1]));
  const contribs = meta ? allOf(meta, 'contrib').filter((c) => !c.attrs['contrib-type'] || c.attrs['contrib-type'] === 'author' || book) : [];
  const authors = contribs.map((c): MetaAuthor => {
    const affs = kids(c).filter((x) => x.name === 'xref' && x.attrs['ref-type'] === 'aff')
      .flatMap((x) => (x.attrs.rid ?? '').split(/\s+/)).map((id) => affIndex.get(id)).filter((n): n is number => n !== undefined);
    const orcid = kids(c).find((x) => x.name === 'contrib-id' && x.attrs['contrib-id-type'] === 'orcid');
    return { name: personName(c), affs, corresponding: c.attrs.corresp === 'yes', ...(orcid ? { orcid: clean(textOf(orcid)) } : {}) };
  });
  const journalMeta = allOf(root, 'journal-meta')[0];
  const journal = clean(textOf(child(child(journalMeta, 'journal-title-group'), 'journal-title')));
  const volume = textOf(child(meta, 'volume'));
  const issue = textOf(child(meta, 'issue'));
  const fpage = textOf(child(meta, 'fpage'));
  const lpage = textOf(child(meta, 'lpage'));
  const elocation = textOf(child(meta, 'elocation-id'));
  const pages = fpage ? `${fpage}${lpage ? `–${lpage}` : ''}` : elocation;
  const citation = [volume && `${volume}${issue ? `(${issue})` : ''}`, pages].filter(Boolean).join(': ');
  const doi = meta && kids(meta).find((x) => (x.name === 'article-id' || x.name === 'book-id') && x.attrs['pub-id-type'] === 'doi');
  return {
    kind: root.name,
    ...(journal ? { journal } : {}),
    ...(citation ? { citation } : {}),
    ...(doi ? { doi: clean(textOf(doi)) } : {}),
    ...(title ? { title } : {}),
    ...(subtitle ? { subtitle } : {}),
    authors,
    affiliations,
    abstracts: meta ? kids(meta).filter((x) => x.name === 'abstract') : [],
    keywords: meta ? allOf(meta, 'kwd').map((k) => clean(textOf(k))).filter(Boolean) : [],
  };
}
