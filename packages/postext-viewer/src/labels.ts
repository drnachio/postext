import type { AnnotationKind } from 'postext/annotate';
import type { VDTPage } from 'postext';
import type { ViewerLabels, ViewerOptions } from './types.js';

export const DEFAULT_LABELS: ViewerLabels = {
  viewer: 'Document pages',
  page: 'Page {n} of {count}',
  selection: '{count} characters selected',
  selectionCleared: 'Selection cleared',
  annotation: '{kind}: {text}',
  caretLine: '{text}',
  input: 'Page text',
  kinds: {
    highlight: 'Highlight',
    underline: 'Underline',
    strike: 'Deletion',
    replace: 'Replacement',
    insert: 'Insertion',
    note: 'Note',
    box: 'Box',
  } satisfies Record<AnnotationKind, string>,
};

export function labelsOf(given: ViewerOptions['labels']): ViewerLabels {
  return { ...DEFAULT_LABELS, ...given, kinds: { ...DEFAULT_LABELS.kinds, ...given?.kinds } };
}

/** A label with its `{name}` slots filled. */
export function fill(template: string, values: Record<string, string | number>): string {
  return template.replace(/\{(\w+)\}/g, (all, name: string) => (name in values ? String(values[name]) : all));
}

/** A page's accessible name. */
export function pageName(label: ViewerLabels['page'], page: VDTPage, index: number, count: number): string {
  if (typeof label === 'function') return label(page, index, count);
  return fill(label, { n: index + 1, count, label: page.pageLabel ?? String(index + 1) });
}

/** What a page's die cut takes from it, for `data-cut`: `'holes'`,
 *  `'outline'`, both, or null for a page that is a whole rectangle. */
export function cutOf(page: VDTPage): string | null {
  const cut = page.dieCut;
  const parts = [cut?.holes.length ? 'holes' : '', cut?.outline ? 'outline' : ''].filter(Boolean);
  return parts.length ? parts.join(' ') : null;
}

/** The attributes of a page's element that are the viewer's own. */
const OWN = new Set(['data-page', 'data-page-label', 'data-page-id', 'data-cut', 'data-side', 'role', 'aria-label', 'style']);

export interface PageDress {
  attributes: Map<string, string>;
  classes: string[];
}

/** What a host's `pageAttributes` answered, as attributes and classes. */
export function readDress(given: Record<string, string | number | boolean | null | undefined> | null | undefined): PageDress {
  const attributes = new Map<string, string>();
  let classes: string[] = [];
  for (const [name, value] of Object.entries(given ?? {})) {
    if (value === null || value === undefined || value === false) continue;
    if (name === 'class') classes = [...new Set(String(value).split(/\s+/).filter((c) => c && c !== 'pv-page'))];
    else if (!OWN.has(name.toLowerCase())) attributes.set(name, value === true ? '' : String(value));
  }
  return { attributes, classes };
}

/** What to write on the element to go from one dress to the next. */
export function dressChanges(held: PageDress, next: PageDress): { set: [string, string][]; remove: string[]; addClasses: string[]; removeClasses: string[] } {
  return {
    set: [...next.attributes].filter(([name, value]) => held.attributes.get(name) !== value),
    remove: [...held.attributes.keys()].filter((name) => !next.attributes.has(name)),
    addClasses: next.classes.filter((c) => !held.classes.includes(c)),
    removeClasses: held.classes.filter((c) => !next.classes.includes(c)),
  };
}
