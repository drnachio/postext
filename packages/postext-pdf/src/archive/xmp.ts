/**
 * One XMP packet for every standard a file declares (#1962): PDF/A
 * (`pdfaid`), PDF/UA-1 or 2 (`pdfuaid`, #1995) and PDF/X (`pdfxid`), with the Dublin
 * Core and `xmp:` fields the Info dictionary repeats. PDF/A-2 and 3 allow
 * only their predefined schemas unless a `pdfaExtension` describes the
 * others: the packet carries that description for `pdfuaid` and `pdfxid`,
 * PRISM (#1964) and W3C TDMRep (#2413).
 */

import { TDMREP_XMP_NAMESPACE, type TdmReservation } from 'postext';

/** What the packet says. Dates are one instant, written to the second. */
export interface XmpMeta {
  title: string;
  /** The authors, each a `dc:creator` entry. */
  authors?: string[];
  lang?: string;
  /** `dc:description` (and the Info `Subject`). */
  description?: string;
  /** `pdf:Keywords` (and the Info `Keywords`), and each as `dc:subject`. */
  keywords?: string[];
  publisher?: string;
  rights?: string;
  /** `dc:identifier`: a DOI, ISBN or URN. */
  identifier?: string;
  /** A journal article's PRISM fields (#1964). */
  prism?: XmpPrism;
  /** `xmpRights:WebStatement`: the address of the licence. */
  webStatement?: string;
  /** W3C TDMRep (#2413): `tdm:reservation` and `tdm:policy`. */
  tdm?: TdmReservation;
  producer: string;
  creatorTool: string;
  date: Date;
  /** `xmpMM:DocumentID` / `InstanceID`, a UUID. */
  documentId?: string;
  pdfa?: { part: 1 | 2 | 3 | 4; level: 'a' | 'b' | 'u' | 'f' | '' };
  pdfua?: boolean;
  /** PDF/UA-2 (#1995): `pdfuaid:part` 2 and `pdfuaid:rev`. */
  pdfua2?: boolean;
  pdfx?: string;
  /** PDF/X-1a and PDF/X-4 write `pdf:Trapped`. */
  trapped?: boolean;
}

/** The PRISM basic fields of a journal article (#1964), what indexers
 *  and reference managers read from a PDF. */
export interface XmpPrism {
  doi?: string;
  /** The DOI's address, `prism:url`. */
  url?: string;
  publicationName?: string;
  issn?: string;
  eIssn?: string;
  volume?: string;
  number?: string;
  startingPage?: string;
  endingPage?: string;
  /** `prism:pageRange` when there are no pages: the article number. */
  pageRange?: string;
  /** `prism:aggregationType`: `journal`. */
  aggregationType?: string;
}

/** The PRISM properties written, in order, with their XMP value types
 *  (for the PDF/A-2/3 extension schema). */
const PRISM_PROPS: [keyof XmpPrism, string, string][] = [
  ['aggregationType', 'Text', 'Type of publication the article belongs to'],
  ['publicationName', 'Text', 'Title of the journal'],
  ['issn', 'Text', 'ISSN of the print journal'],
  ['eIssn', 'Text', 'ISSN of the electronic journal'],
  ['volume', 'Text', 'Volume of the journal'],
  ['number', 'Text', 'Issue of the journal'],
  ['startingPage', 'Text', 'First page of the article'],
  ['endingPage', 'Text', 'Last page of the article'],
  ['pageRange', 'Text', 'Pages or article number'],
  ['doi', 'Text', 'Digital Object Identifier of the article'],
  ['url', 'URL', 'Address of the article'],
];

/** The TDMRep properties (#2413), for the PDF/A-1/2/3 extension schema:
 *  set by the rights holder, so `external`. */
const TDM_PROPS: [string, string, string][] = [
  ['reservation', 'Integer', 'Whether text and data mining rights are reserved (1) or not (0)'],
  ['policy', 'URL', 'Address of the text and data mining policy'],
];

/** The TDMRep properties of a packet (#2413). */
export function tdmProperties(tdm: TdmReservation): string[] {
  const out = [`<tdm:reservation>${tdm.reservation}</tdm:reservation>`];
  if (tdm.policy) out.push(`<tdm:policy>${xmlEscape(tdm.policy)}</tdm:policy>`);
  return out;
}

export function xmlEscape(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

/** A date as XMP writes it: to the second, in UTC. */
export function xmpDate(d: Date): string {
  return d.toISOString().replace(/\.\d{3}Z$/, 'Z');
}

const NS = {
  pdfuaid: 'http://www.aiim.org/pdfua/ns/id/',
  pdfxid: 'http://www.npes.org/pdfx/ns/id/',
  prism: 'http://prismstandard.org/namespaces/basic/2.0/',
  xmpRights: 'http://ns.adobe.com/xap/1.0/rights/',
  tdm: TDMREP_XMP_NAMESPACE,
};

/** The `pdfaExtension` description of a schema PDF/A-2/3 does not define. */
function extensionSchema(name: string, prefix: string, uri: string, props: [string, string, string][], category: 'internal' | 'external' = 'internal'): string {
  const rows = props.map(([prop, type, description]) =>
    '<rdf:li rdf:parseType="Resource">' +
    `<pdfaProperty:name>${prop}</pdfaProperty:name><pdfaProperty:valueType>${type}</pdfaProperty:valueType>` +
    `<pdfaProperty:category>${category}</pdfaProperty:category><pdfaProperty:description>${description}</pdfaProperty:description>` +
    '</rdf:li>').join('');
  return '<rdf:li rdf:parseType="Resource">' +
    `<pdfaSchema:schema>${name}</pdfaSchema:schema><pdfaSchema:namespaceURI>${uri}</pdfaSchema:namespaceURI>` +
    `<pdfaSchema:prefix>${prefix}</pdfaSchema:prefix><pdfaSchema:property><rdf:Seq>${rows}</rdf:Seq></pdfaSchema:property>` +
    '</rdf:li>';
}

/** The XMP packet of a file. */
export function buildXmp(meta: XmpMeta): string {
  const when = xmpDate(meta.date);
  const alt = (v: string) => `<rdf:Alt><rdf:li xml:lang="x-default">${xmlEscape(v)}</rdf:li></rdf:Alt>`;
  const bag = (vs: string[]) => `<rdf:Bag>${vs.map((v) => `<rdf:li>${xmlEscape(v)}</rdf:li>`).join('')}</rdf:Bag>`;
  const lines: string[] = [];
  lines.push(`<dc:title>${alt(meta.title)}</dc:title>`);
  if (meta.authors?.length) lines.push(`<dc:creator><rdf:Seq>${meta.authors.map((a) => `<rdf:li>${xmlEscape(a)}</rdf:li>`).join('')}</rdf:Seq></dc:creator>`);
  if (meta.description) lines.push(`<dc:description>${alt(meta.description)}</dc:description>`);
  if (meta.keywords?.length) lines.push(`<dc:subject>${bag(meta.keywords)}</dc:subject>`);
  if (meta.lang) lines.push(`<dc:language>${bag([meta.lang])}</dc:language>`);
  if (meta.publisher) lines.push(`<dc:publisher>${bag([meta.publisher])}</dc:publisher>`);
  if (meta.rights) lines.push(`<dc:rights>${alt(meta.rights)}</dc:rights>`);
  if (meta.identifier) lines.push(`<dc:identifier>${xmlEscape(meta.identifier)}</dc:identifier>`);
  lines.push('<dc:format>application/pdf</dc:format>');
  lines.push(`<pdf:Producer>${xmlEscape(meta.producer)}</pdf:Producer>`);
  if (meta.keywords?.length) lines.push(`<pdf:Keywords>${xmlEscape(meta.keywords.join(', '))}</pdf:Keywords>`);
  if (meta.trapped) lines.push('<pdf:Trapped>False</pdf:Trapped>');
  lines.push(`<xmp:CreatorTool>${xmlEscape(meta.creatorTool)}</xmp:CreatorTool>`);
  lines.push(`<xmp:CreateDate>${when}</xmp:CreateDate>`, `<xmp:ModifyDate>${when}</xmp:ModifyDate>`, `<xmp:MetadataDate>${when}</xmp:MetadataDate>`);
  if (meta.documentId) {
    lines.push(`<xmpMM:DocumentID>uuid:${meta.documentId}</xmpMM:DocumentID>`, `<xmpMM:InstanceID>uuid:${meta.documentId}</xmpMM:InstanceID>`);
    if (meta.pdfx) lines.push('<xmpMM:VersionID>1</xmpMM:VersionID>', '<xmpMM:RenditionClass>default</xmpMM:RenditionClass>');
  }
  if (meta.pdfa) {
    lines.push(`<pdfaid:part>${meta.pdfa.part}</pdfaid:part>`);
    if (meta.pdfa.part === 4) lines.push('<pdfaid:rev>2020</pdfaid:rev>');
    if (meta.pdfa.level) lines.push(`<pdfaid:conformance>${meta.pdfa.level.toUpperCase()}</pdfaid:conformance>`);
  }
  if (meta.pdfua) lines.push(meta.pdfua2 ? '<pdfuaid:part>2</pdfuaid:part>' : '<pdfuaid:part>1</pdfuaid:part>');
  if (meta.pdfua && meta.pdfua2) lines.push('<pdfuaid:rev>2024</pdfuaid:rev>');
  if (meta.pdfx) lines.push(`<pdfxid:GTS_PDFXVersion>${xmlEscape(meta.pdfx)}</pdfxid:GTS_PDFXVersion>`);
  const prism = PRISM_PROPS.filter(([k]) => meta.prism?.[k]);
  for (const [k] of prism) lines.push(`<prism:${k}>${xmlEscape(meta.prism![k]!)}</prism:${k}>`);
  if (meta.webStatement) lines.push(`<xmpRights:WebStatement>${xmlEscape(meta.webStatement)}</xmpRights:WebStatement>`);
  if (meta.tdm) lines.push(...tdmProperties(meta.tdm));

  // PDF/A-2 and 3 read only the schemas they define, unless described.
  const schemas: string[] = [];
  if (meta.pdfa && meta.pdfa.part < 4) {
    if (meta.pdfua) schemas.push(extensionSchema('PDF/UA identification schema', 'pdfuaid', NS.pdfuaid, [['part', 'Integer', 'Indicates, which part of ISO 14289 standard is followed']]));
    if (meta.pdfx) schemas.push(extensionSchema('PDF/X ID Schema', 'pdfxid', NS.pdfxid, [['GTS_PDFXVersion', 'Text', 'ID of PDF/X standard']]));
    if (prism.length) schemas.push(extensionSchema('PRISM Basic Metadata', 'prism', NS.prism, prism));
    if (meta.tdm) schemas.push(extensionSchema('W3C TDMRep', 'tdm', NS.tdm, TDM_PROPS, 'external'));
    if (meta.trapped) schemas.push(extensionSchema('Adobe PDF Schema', 'pdf', 'http://ns.adobe.com/pdf/1.3/', [['Trapped', 'Text', 'Whether the document has been trapped']]));
  }
  const extension = schemas.length
    ? '<rdf:Description rdf:about="" xmlns:pdfaExtension="http://www.aiim.org/pdfa/ns/extension/"' +
      ' xmlns:pdfaSchema="http://www.aiim.org/pdfa/ns/schema#" xmlns:pdfaProperty="http://www.aiim.org/pdfa/ns/property#">\n' +
      `<pdfaExtension:schemas><rdf:Bag>${schemas.join('')}</rdf:Bag></pdfaExtension:schemas>\n</rdf:Description>\n`
    : '';

  return (
    '<?xpacket begin="﻿" id="W5M0MpCehiHzreSzNTczkc9d"?>\n' +
    '<x:xmpmeta xmlns:x="adobe:ns:meta/">\n' +
    '<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">\n' +
    '<rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/"' +
    ' xmlns:pdf="http://ns.adobe.com/pdf/1.3/" xmlns:xmp="http://ns.adobe.com/xap/1.0/"' +
    ' xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/"' +
    (meta.pdfa ? ' xmlns:pdfaid="http://www.aiim.org/pdfa/ns/id/"' : '') +
    (meta.pdfua ? ` xmlns:pdfuaid="${NS.pdfuaid}"` : '') +
    (meta.pdfx ? ` xmlns:pdfxid="${NS.pdfxid}"` : '') +
    (prism.length ? ` xmlns:prism="${NS.prism}"` : '') +
    (meta.webStatement ? ` xmlns:xmpRights="${NS.xmpRights}"` : '') +
    (meta.tdm ? ` xmlns:tdm="${NS.tdm}"` : '') +
    '>\n' + lines.join('\n') + '\n</rdf:Description>\n' + extension +
    '</rdf:RDF>\n</x:xmpmeta>\n' +
    // Room to edit the packet in place, as XMP writers leave.
    `${' '.repeat(99)}\n`.repeat(20) +
    '<?xpacket end="w"?>'
  );
}
