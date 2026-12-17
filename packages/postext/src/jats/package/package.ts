// The article packed for delivery (#1964): a zip of the XML and its
// figures, PubMed Central's flat package (XML, PDF and figures side by
// side, named after the article) or a NISO MECA package (a manifest
// naming each item by its role, the files in `content/`).

import { strToU8, zipSync, type Zippable } from '../../util/compress.js';
import type { JatsResult } from '../types.js';
import { attr, el, esc } from '../xml.js';
import { mediaTypeOf } from '../body/assets.js';

export type JatsPackageKind = 'zip' | 'pmc' | 'meca';

/** What a package holds: the XML and its figures (a JATS or a BITS
 *  result). */
type Packed = Pick<JatsResult, 'xml' | 'assets'>;

export interface JatsPackageOptions {
  kind: JatsPackageKind;
  /** File names: `<name>.xml`, `<name>.pdf`. */
  name: string;
  /** The article's PDF. */
  pdf?: Uint8Array;
}

/** A fixed date for every entry: the same article gives the same bytes. */
const MTIME = new Date(Date.UTC(2000, 0, 1));
// The namespace the MECA 1.0 manifest DTD fixes.
const MECA_NS = 'https://manuscriptexchange.org/schema/manifest';

const basename = (p: string): string => p.slice(p.lastIndexOf('/') + 1);

/** The XML with every figure named by its file name alone (a flat
 *  package). */
function flatXml(r: Packed): string {
  let xml = r.xml;
  for (const a of r.assets) {
    const flat = basename(a.path);
    if (flat !== a.path) xml = xml.split(`xlink:href="${attr(a.path)}"`).join(`xlink:href="${attr(flat)}"`);
  }
  return xml;
}

function mecaManifest(r: Packed, name: string, pdf: boolean): string {
  const item = (type: string, href: string, media: string, description?: string) =>
    el('item', { 'item-type': type }, (description ? el('item-description', undefined, esc(description)) : '') + el('instance', { 'media-type': media, 'xlink:href': href }));
  const items = [
    item('article-metadata', `content/${name}.xml`, 'application/xml', 'Article in JATS XML'),
    ...(pdf ? [item('manuscript', `content/${name}.pdf`, 'application/pdf', 'Typeset article')] : []),
    ...r.assets.map((a) => item('figure', `content/${a.path}`, a.mediaType || mediaTypeOf(a.path.split('.').pop() ?? ''))),
  ];
  return `<?xml version="1.0" encoding="UTF-8"?>\n<manifest xmlns="${MECA_NS}" xmlns:xlink="http://www.w3.org/1999/xlink" manifest-version="1">\n  ${items.join('\n  ')}\n</manifest>\n`;
}

/** The package's zip bytes. */
export function jatsPackage(result: Packed, options: JatsPackageOptions): Uint8Array {
  const { kind, name, pdf } = options;
  const files: Zippable = {};
  const put = (path: string, bytes: Uint8Array) => { files[path] = [bytes, { mtime: MTIME }]; };
  if (kind === 'pmc') {
    put(`${name}.xml`, strToU8(flatXml(result)));
    if (pdf) put(`${name}.pdf`, pdf);
    for (const a of result.assets) put(basename(a.path), a.bytes);
  } else if (kind === 'meca') {
    put('manifest.xml', strToU8(mecaManifest(result, name, !!pdf)));
    put(`content/${name}.xml`, strToU8(result.xml));
    if (pdf) put(`content/${name}.pdf`, pdf);
    for (const a of result.assets) put(`content/${a.path}`, a.bytes);
  } else {
    put(`${name}.xml`, strToU8(result.xml));
    if (pdf) put(`${name}.pdf`, pdf);
    for (const a of result.assets) put(a.path, a.bytes);
  }
  return zipSync(files, { level: 6 });
}
