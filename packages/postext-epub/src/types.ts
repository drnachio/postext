// The public contract of postext-epub and the publication model shared by
// the two renditions and the package writer.
//
//   renderToEpub(docs, options)          public entry (index.ts)
//     ├─ buildFixedPublication(...)      fixed/      one XHTML per printed page
//     ├─ buildReflowablePublication(...) reflowable/ one XHTML per chapter
//     └─ packEpub(publication)           package/    OCF zip, OPF, nav, NCX
//   readEpub(bytes)                      package/    what a viewer needs
//
// Both renditions read the same input: the book's laid-out print documents,
// one VDTDocument per chapter in book order (the chain the PDF backend
// renders), so numbering, footnotes, citations, cross-references, the TOC and
// the index arrive resolved.

import type { EpubDeliveryConfig, EpubDeliveryEstimate, EpubImagesConfig, SvgFontProvider, TdmReservation, VDTDocument } from 'postext';

/** The two values of the EPUB 3 `rendition:layout` property, as the
 *  industry names them: a fixed layout (`pre-paginated`, FXL) reproduces
 *  every printed page; a reflowable book (the EPUB default) reflows its text
 *  to the reader's screen and settings. */
export type EpubLayout = 'fixed' | 'reflowable';

/** Book metadata written to the package document. */
export interface EpubMetadata {
  title: string;
  subtitle?: string;
  /** Authors, in order (`dc:creator`, role `aut`). */
  creators?: string[];
  /** BCP 47 tag of the book's language (`dc:language`, `xml:lang`). */
  language: string;
  /** Unique identifier: an ISBN (`urn:isbn:…` or bare digits), a URN or a
   *  URL. When absent, a stable `urn:uuid:` is derived from the title,
   *  creators and language, so regenerating a book keeps its identity. */
  identifier?: string;
  /** Publication date (`dc:date`), ISO 8601. */
  date?: string;
  publisher?: string;
  rights?: string;
  description?: string;
  /** Subjects or keywords, one `dc:subject` each. */
  subjects?: string[];
  /** `dcterms:modified`; defaults to now (pass one for reproducible output). */
  modified?: Date;
  /** W3C TDMRep (#2413): `tdm:reservation` and, with `reservation: 1`,
   *  `tdm:policy`, under the `tdm` prefix the package declares. Read it
   *  from the front matter with `readTdm` (postext). */
  tdm?: TdmReservation;
}

/** One font face the book embeds: every family its pages or styles use. */
export interface EpubFontFile {
  family: string;
  /** A weight (`400`) or a variable range (`'100 900'`). */
  weight: number | string;
  style: 'normal' | 'italic';
  bytes: Uint8Array;
  format: 'woff2' | 'woff' | 'ttf' | 'otf';
  /** CSS `unicode-range` of a subset file (Google Fonts slices). */
  unicodeRange?: string;
  /** False for a face the book may be set with but whose file must not be
   *  handed on (`CustomFontFamily.redistributable`): it is never written
   *  into the EPUB, neither as a book font nor inside an SVG picture, and
   *  an SVG that names it is reported as `fontWithheld`. Default true. */
  redistributable?: boolean;
}

/** How SVG pictures get the book's fonts (#630). An SVG is shown as an
 *  image, which cannot see the book's fonts, so the faces its text names
 *  are embedded in it as `@font-face` data URIs: from `fonts` first, then
 *  from `provider`. */
export interface EpubSvgFontOptions {
  /** Embed them at all. Default true (also off under
   *  `diagramStyle.inlineFonts: false`, and for a resource with
   *  `svg.inlineFonts: false`). */
  inline?: boolean;
  /** Where a family `fonts` lacks comes from (a face only an SVG label
   *  uses). The contract of postext-pdf's `PdfFontProvider`. */
  provider?: SvgFontProvider;
  /** Families to leave out, besides those of `fonts` marked
   *  `redistributable: false`. */
  withhold?: (family: string) => boolean;
  /** The open family set under the name of a family that is left out (one
   *  `withhold` names, or a face of `fonts` marked `redistributable:
   *  false`; #993): `provider` is asked for its face of the same weight and
   *  slant, which goes into the picture under the withheld family's name,
   *  so the text keeps its width and its reference. Without one, or when
   *  the stand-in has no face, the family is left out and reported as
   *  `fontWithheld`. `exportStandInOf(config.customFonts, family)` reads it
   *  from the book's `fallback`. */
  standIn?: (family: string) => string | undefined;
  /** Most font bytes embedded in one SVG. Default 2 MiB. */
  maxBytes?: number;
}

/** Bytes of a resource picture by its `fileId` (bitmap or SVG source), with
 *  its media type (`image/png`, `image/jpeg`, `image/webp`, `image/gif`,
 *  `image/svg+xml`). Undefined when the host has none. */
export type EpubResourceBytes = (
  fileId: string,
) => { bytes: Uint8Array; mediaType: string } | undefined | Promise<{ bytes: Uint8Array; mediaType: string } | undefined>;

/** The cover of the book: its picture, its alternative text and whether it
 *  also shows as the first page. */
export interface EpubCover {
  bytes: Uint8Array;
  mediaType: 'image/jpeg' | 'image/png' | 'image/webp' | 'image/svg+xml';
  /** Text alternative of the cover picture; defaults to the title. */
  alt?: string;
  /** The picture shows the book's first printed page (a capture of it).
   *  The fixed layout then gives it no page of its own, which would show
   *  the cover twice: it is only the package's cover image (the reading
   *  system's thumbnail) and the first page is the cover document. The
   *  reflowable book, which has no printed pages, opens with it all the
   *  same. */
  showsFirstPage?: boolean;
}

/** How far `renderToEpub` has gone, passed to `onProgress`. */
export interface EpubProgress {
  /** `documents`: content documents being written (pages for the fixed
   *  layout, chapters when reflowable); `resources`: fonts and pictures;
   *  `package`: OPF, navigation and the zip. */
  phase: 'documents' | 'resources' | 'package';
  done: number;
  total: number;
}

/** Something the writer had to set differently from what was asked, passed to
 *  `onWarning`. */
export type EpubWarning =
  /** A picture the host gave no bytes for: set as a placeholder. */
  | { kind: 'missingImage'; fileId: string; resourceId?: string }
  /** A family the documents use with no embedded face: readers fall back. */
  | { kind: 'missingFont'; family: string; weight?: number | string; style?: string }
  /** Something the rendition could not express (named in `detail`). */
  | { kind: 'unsupported'; detail: string }
  /** A family an SVG picture's text names had no face to embed in it: the
   *  reader sets that text in a fallback face (#630). */
  | { kind: 'svgFontUnavailable'; fileId: string; family: string; weight: number; style: 'normal' | 'italic' }
  /** The faces an SVG picture's text names exceed the size cap: none was
   *  embedded in it. */
  | { kind: 'svgFontsTooLarge'; fileId: string; bytes: number; maxBytes: number }
  /** A family an SVG picture names was left out of it because it is not
   *  redistributable: readers fall back. Once per family. */
  | { kind: 'fontWithheld'; family: string; fileId?: string }
  /** Pictures were to be made lighter (`epubGeneration.images`) but the
   *  host has no picture encoder: they went in as they are (#1882). */
  | { kind: 'imagesNotOptimized'; count: number }
  /** The file weighs more than `epubGeneration.delivery.warnAboveMb`. */
  | { kind: 'epubWeight'; megabytes: number; limit: number };

/** What a picture encoder is asked (#1882): the longest side to scale down
 *  to (`0` keeps the size), the JPEG quality (1–100), and the format to
 *  write: the given one, or `'auto'` (JPEG, PNG when the picture has
 *  transparency). */
export interface EpubImageEncodeRequest {
  maxLongSide: number;
  quality: number;
  to: 'image/jpeg' | 'image/png' | 'image/webp' | 'auto';
}

/** Decodes a raster picture, scales it and encodes it as asked; undefined
 *  when it cannot. A browser page or worker has one built in
 *  (`canvasImageEncoder`); other hosts pass their own (the CLI's Skia). */
export type EpubImageEncoder = (
  picture: { bytes: Uint8Array; mediaType: string },
  request: EpubImageEncodeRequest,
) => Promise<{ bytes: Uint8Array; mediaType: string } | undefined>;

/** What a file of the EPUB archive is. */
export type EpubFileKind = 'image' | 'font' | 'text' | 'style' | 'script' | 'video' | 'other';

/** One file of the archive. */
export interface EpubWeightEntry {
  path: string;
  /** Bytes as stored in the archive (compressed). */
  bytes: number;
  /** Bytes once unpacked. */
  size: number;
  kind: EpubFileKind;
}

/** The weight of a written EPUB and what it costs to deliver (#1882). */
export interface EpubWeightReport {
  totalBytes: number;
  fileCount: number;
  /** The heaviest files, the heaviest first (`delivery.heaviest` of them). */
  heaviest: EpubWeightEntry[];
  /** Stored bytes by kind of file. */
  byKind: Record<EpubFileKind, number>;
  /** The pictures made lighter for the EPUB (`epubGeneration.images`). */
  images: {
    changed: number;
    /** Of them, written in another format (WebP as JPEG or PNG). */
    converted: number;
    savedBytes: number;
    changes: { fileId: string; before: number; after: number; fromType: string; toType: string }[];
  };
  /** The store's delivery fee and the royalty left at each list price. */
  delivery: EpubDeliveryEstimate;
  /** Over `delivery.warnAboveMb`. */
  overLimit: boolean;
}

/** Options of `renderToEpub`: the layout, metadata, fonts, image bytes, cover
 *  and progress. */
export interface RenderToEpubOptions {
  layout: EpubLayout;
  metadata: EpubMetadata;
  fonts?: EpubFontFile[];
  /** The book's fonts inside its SVG pictures (#630); see
   *  {@link EpubSvgFontOptions}. */
  svgFonts?: EpubSvgFontOptions;
  resourceBytes?: EpubResourceBytes;
  /** The cover picture. Without one, the fixed layout uses the book's first
   *  page as its cover document and the reflowable book has no cover image. */
  cover?: EpubCover;
  onProgress?: (progress: EpubProgress) => void;
  onWarning?: (warning: EpubWarning) => void;
  signal?: AbortSignal;
  /** The output the book's links take `links.style` for (#1402): `'epub'`
   *  (the default), or `'scorm'` when a SCORM package is written from it. */
  linkOutput?: 'epub' | 'scorm';
  /** Fixed layout with comic pages (`:::page`): add Kindle Panel View, a
   *  tap target over each panel that magnifies it (KF8 region
   *  magnification, `app-amzn-magnify`), and the Kindle comic metadata.
   *  Each target holds a copy of its page's comic, hidden until tapped, so
   *  pages grow by one copy per panel: for books bound for Kindle
   *  (Kindle Previewer / KDP). Default false; the region-based navigation
   *  every reading system may use is written either way. */
  kindlePanelView?: boolean;
  /** How pictures go into the file (#1882); over the first document's
   *  `epubGeneration.images`. */
  images?: EpubImagesConfig;
  /** The delivery-fee settings of the weight report; over the first
   *  document's `epubGeneration.delivery`. */
  delivery?: EpubDeliveryConfig;
  /** Scales and re-encodes pictures when `images` asks for it. Defaults to
   *  `canvasImageEncoder` where the realm has `OffscreenCanvas`. */
  imageEncoder?: EpubImageEncoder;
  /** The file's weight report, once it is written. */
  onReport?: (report: EpubWeightReport) => void;
}

/** The input both renditions read. */
export type EpubSource = readonly VDTDocument[];

// ---------------------------------------------------------------------------
// Publication model: what a rendition produces and packEpub writes.
// Every `href` is relative to the package document (`OEBPS/content.opf`).
// ---------------------------------------------------------------------------

/** A file of the publication, listed in the package manifest. */
export interface EpubItem {
  /** Manifest id (an XML NCName). */
  id: string;
  href: string;
  mediaType: string;
  data: Uint8Array | string;
  /** Manifest properties (`nav`, `cover-image`, `svg`, `mathml`,
   *  `remote-resources`…). */
  properties?: string[];
  /** A resource read from the web (a video's production address, #454):
   *  declared in the manifest by its absolute `href`, not written in the
   *  container (`data` is then empty). */
  remote?: true;
}

/** An entry of the reading order: which manifest item, and whether it is
 *  linear. */
export interface EpubSpineEntry {
  idref: string;
  linear?: boolean;
  /** Spine itemref properties (`page-spread-left`, `page-spread-right`,
   *  `rendition:page-spread-center`, `rendition:layout-pre-paginated`…). */
  properties?: string[];
  /** The input document (its index in `EpubSource`) the content document
   *  comes from, for a host that packs the publication otherwise (a SCORM
   *  package, #1265). Not written in the package. Absent on the cover. */
  doc?: number;
}

/** An entry of the table of contents, with the entries under it. */
export interface EpubNavPoint {
  label: string;
  href: string;
  children?: EpubNavPoint[];
}

/** One printed page in the `page-list` navigation. */
export interface EpubPageTarget {
  label: string;
  href: string;
}

/** A landmark of the navigation document: the cover, the contents, the start
 *  of the text. */
export interface EpubLandmark {
  /** `epub:type` value: `cover`, `titlepage`, `toc`, `frontmatter`,
   *  `bodymatter`, `backmatter`, `index`, `bibliography`… */
  type: string;
  label: string;
  href: string;
}

/** A list of the navigation document other than the contents (#1949). */
export interface EpubNavList {
  /** `epub:type`: `loi`, `lot` or `lov`. */
  type: 'loi' | 'lot' | 'lov';
  label: string;
  items: EpubPageTarget[];
}

/** Accessibility metadata (EPUB Accessibility 1.1, schema.org terms). */
export interface EpubAccessibility {
  accessModes: string[];
  accessModesSufficient: string[];
  features: string[];
  hazards: string[];
  summary: string;
  /** `dcterms:conformsTo`, e.g. `EPUB Accessibility 1.1 - WCAG 2.2 Level AA`;
   *  omitted when the book makes no claim. */
  conformsTo?: string;
}

/** A whole book before it is zipped: its files, reading order, navigation and
 *  metadata. */
export interface EpubPublication {
  layout: EpubLayout;
  metadata: EpubMetadata;
  items: EpubItem[];
  spine: EpubSpineEntry[];
  toc: EpubNavPoint[];
  pageList: EpubPageTarget[];
  landmarks: EpubLandmark[];
  /** The lists of illustrations, tables and videos the book prints
   *  (`:::toc{of}`, #1949), written in the navigation document as `nav`
   *  elements of that type, hidden like the landmarks. */
  lists?: EpubNavList[];
  pageProgression: 'ltr' | 'rtl';
  /** A reflowable book set in vertical lines (Chinese, Japanese): the
   *  package names its writing mode (`primary-writing-mode`), which some
   *  reading systems read before they open a content document (#428). */
  writingMode?: 'vertical-rl' | 'horizontal-rl';
  /** Kindle comic metadata (fixed layout with comic pages and
   *  {@link RenderToEpubOptions.kindlePanelView}): `book-type`,
   *  `original-resolution` and `RegionMagnification`. */
  kindle?: { comic: true; originalResolution: { width: number; height: number }; regionMagnification: boolean };
  /** Fixed-layout rendition properties. */
  fixed?: {
    spread: 'none' | 'landscape' | 'both' | 'auto';
    orientation?: 'auto' | 'portrait' | 'landscape';
    /** Page size in CSS px, for readers that look at it. */
    viewport: { width: number; height: number };
  };
  accessibility: EpubAccessibility;
}

// ---------------------------------------------------------------------------
// Reading a generated file back (viewers).
// ---------------------------------------------------------------------------

/** What `readEpub` finds in an EPUB. */
export interface ReadEpubResult {
  layout: EpubLayout;
  metadata: { title: string; language: string; identifier: string; creators: string[] };
  pageProgression: 'ltr' | 'rtl';
  /** Every file by its zip path. */
  files: Map<string, Uint8Array>;
  /** Directory of the package document inside the zip (`OEBPS/`). */
  root: string;
  /** Manifest by id: zip path and media type. */
  manifest: Map<string, { path: string; mediaType: string; properties: string[] }>;
  /** Spine in reading order: zip path and itemref properties. */
  spine: { id: string; path: string; linear: boolean; properties: string[] }[];
  /** Table of contents from the nav document (`path#fragment` targets). */
  toc: EpubNavPoint[];
  pageList: EpubPageTarget[];
  /** Fixed layout page size (from the OPF/first page viewport). */
  viewport?: { width: number; height: number };
  /** Path of the cover picture, if any. */
  coverPath?: string;
}
