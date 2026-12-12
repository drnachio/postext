// The article's works as `ref-list` (#1964): each `ref` with its
// structured `element-citation`, its `mixed-citation` as the citation
// style prints it, or both (SciELO asks for both).

import type { JatsContext } from '../context.js';
import { el, esc } from '../xml.js';
import { elementCitation, isStructured, plainCitation, publicationType } from './cslElement.js';
import { htmlToJats } from './html.js';

const TITLES: Record<string, string> = {
  en: 'References', es: 'Referencias', pt: 'Referências', fr: 'Références', de: 'Literatur', it: 'Bibliografia', ca: 'Referències',
};

export const langTitle = (table: Record<string, string>, lang: string): string => table[lang.split('-')[0]!.toLowerCase()] ?? table.en!;

/** `<ref-list>`, or '' when the article lists no work. */
export function refList(ctx: JatsContext): string {
  const works = ctx.citations?.works() ?? [];
  if (!works.length) return '';
  const mode = ctx.settings.references;
  if (mode !== 'element' && !ctx.citations?.formatted) {
    ctx.warn('citationsUnformatted', 'No citation processor is loaded: mixed-citation holds a plain reference written from the data');
  }
  const refs = works.map(({ item, label, html }) => {
    const id = ctx.citations!.refId(item.id);
    if (!isStructured(item)) ctx.warn('referenceUnstructured', `The reference "${item.id}" lacks an author, a title or a year: its element-citation is incomplete`, item.id);
    let inner = label && ctx.settings.tagSet !== 'authoring' ? el('label', undefined, esc(label.replace(/^\[(.*)\]$/, '$1').replace(/\.$/, ''))) : '';
    if (mode !== 'mixed') inner += elementCitation(item);
    if (mode !== 'element') {
      const text = html ? htmlToJats(html) : esc(plainCitation(item));
      inner += el('mixed-citation', { 'publication-type': publicationType(item) }, text);
    }
    return el('ref', { id }, inner);
  });
  return el('ref-list', undefined, el('title', undefined, esc(langTitle(TITLES, ctx.lang))) + refs.join(''));
}
