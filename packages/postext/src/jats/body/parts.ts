// The article's parts (#1964), written where JATS keeps them: the abstract
// (`:::abstract`, `:::abstract{lang=es}` for a translation) in the front;
// acknowledgments as `ack`, the data availability statement as a `sec
// sec-type="data-availability"` and supplementary material as
// `supplementary-material` in the back (JATS4R); the conflict of interest
// statement as `fn fn-type="coi-statement"` among the author notes.

import type { ContentBlock } from '../../parse/types.js';
import type { Node } from '../../word/semantic/blocks.js';
import { langTitle } from '../back/references.js';
import type { JatsContext } from '../context.js';
import { el, esc } from '../xml.js';
import { mediaTypeOf } from '../values.js';
import { Flow } from './flow.js';

type ContainerNode = Extract<Node, { container: ContentBlock }>;

export interface ArticlePart {
  name: string;
  node: ContainerNode;
}

export interface WrittenParts {
  abstract?: string;
  transAbstracts: { lang: string; xml: string }[];
  /** `fn` elements: the conflict of interest statements. */
  notes: string[];
  /** `ack`, for `back`. */
  back: string;
  /** Data availability and supplementary material sections: in `back`,
   *  or at the end of `body` in the Authoring tag set, whose `back` holds
   *  none (the conflict statement joins them there, as a section). */
  sections: string;
}

const DATA_TITLES: Record<string, string> = {
  en: 'Data availability', es: 'Disponibilidad de datos', pt: 'Disponibilidade de dados', fr: 'Disponibilité des données',
  de: 'Verfügbarkeit der Daten', it: 'Disponibilità dei dati', ca: 'Disponibilitat de les dades',
};
const SUPPLEMENT_TITLES: Record<string, string> = {
  en: 'Supplementary material', es: 'Material suplementario', pt: 'Material suplementar', fr: 'Matériel supplémentaire',
  de: 'Ergänzendes Material', it: 'Materiale supplementare', ca: 'Material suplementari',
};
const COI_TITLES: Record<string, string> = {
  en: 'Competing interests', es: 'Conflicto de intereses', pt: 'Conflito de interesses', fr: 'Conflits d’intérêts',
  de: 'Interessenkonflikte', it: 'Conflitto di interessi', ca: 'Conflicte d’interessos',
};
const ACK_TITLES: Record<string, string> = {
  en: 'Acknowledgments', es: 'Agradecimientos', pt: 'Agradecimentos', fr: 'Remerciements', de: 'Danksagung', it: 'Ringraziamenti', ca: 'Agraïments',
};

const titleEl = (title: string | undefined): string => (title ? el('title', undefined, esc(title)) : '');

/** Write the collected parts. */
export function writeParts(ctx: JatsContext, parts: readonly ArticlePart[]): WrittenParts {
  const out: WrittenParts = { transAbstracts: [], notes: [], back: '', sections: '' };
  const flow = (node: ContainerNode, justPara: boolean) => new Flow(ctx, { justPara }).nodes(node.children).finish();
  const acks: string[] = [];
  const data: string[] = [];
  const supplements: string[] = [];
  const conflicts: string[] = [];
  const authoring = ctx.settings.tagSet === 'authoring';
  for (const { name, node } of parts) {
    const attrs = node.container.containerAttrs ?? {};
    switch (name) {
      case 'abstract': {
        const lang = attrs.lang;
        const xml = titleEl(attrs.title) + (flow(node, true) || el('p'));
        if (lang && lang.toLowerCase() !== ctx.lang.toLowerCase()) out.transAbstracts.push({ lang, xml });
        else if (out.abstract === undefined) out.abstract = xml;
        else out.abstract += flow(node, true);
        break;
      }
      case 'acknowledgments':
      case 'acknowledgements':
        acks.push(flow(node, true));
        break;
      case 'data-availability':
        data.push(flow(node, false));
        break;
      case 'conflict':
        if (authoring) conflicts.push(flow(node, true));
        else out.notes.push(el('fn', { 'fn-type': 'coi-statement', id: ctx.ids.fresh('coi') }, flow(node, true) || el('p')));
        break;
      case 'supplementary': {
        const href = attrs.href ?? attrs.src ?? attrs.file;
        const ext = href?.split(/[?#]/)[0]?.split('.').pop();
        const [mime, sub] = ext ? mediaTypeOf(ext).split('/') : [];
        const body = flow(node, true);
        const caption = attrs.title || body ? el('caption', undefined, titleEl(attrs.title) + body) : '';
        supplements.push(el('supplementary-material', {
          id: ctx.ids.fresh(attrs.id ?? 'supp'),
          'xlink:href': href,
          mimetype: href && mime !== 'application' ? mime : href ? 'application' : undefined,
          'mime-subtype': href ? (mime === 'application' && sub === 'octet-stream' ? undefined : sub) : undefined,
        }, (attrs.label ? el('label', undefined, esc(attrs.label)) : '') + caption));
        break;
      }
    }
  }
  if (acks.length) out.back += el('ack', undefined, el('title', undefined, esc(langTitle(ACK_TITLES, ctx.lang))) + acks.join(''));
  if (data.length) out.sections += el('sec', { 'sec-type': 'data-availability', id: ctx.ids.fresh('data-availability') }, el('title', undefined, esc(langTitle(DATA_TITLES, ctx.lang))) + data.join(''));
  if (supplements.length) out.sections += el('sec', { 'sec-type': 'supplementary-material', id: ctx.ids.fresh('supplementary-material') }, el('title', undefined, esc(langTitle(SUPPLEMENT_TITLES, ctx.lang))) + supplements.join(''));
  if (conflicts.length) out.sections += el('sec', { 'sec-type': 'COI-statement', id: ctx.ids.fresh('coi') }, el('title', undefined, esc(langTitle(COI_TITLES, ctx.lang))) + conflicts.join(''));
  return out;
}
