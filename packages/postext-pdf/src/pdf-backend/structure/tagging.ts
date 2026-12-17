/**
 * Tagged (accessible) PDF support, oriented to PDF/UA-1 (ISO 14289-1).
 *
 * A tagged PDF carries a logical structure tree (`/StructTreeRoot`) whose
 * leaves point at *marked-content sequences* in the page content streams:
 * every painted run is wrapped in `/Tag << /MCID n >> BDC … EMC` and a
 * structure element (`P`, `H1`, `Figure`, `TD`, …) lists the MCIDs it owns.
 * Decoration that carries no meaning — page backgrounds, rules, running
 * headers and footers, cut marks — is wrapped in `/Artifact BMC … EMC`
 * instead so assistive technology skips it. The `/ParentTree` maps each
 * page's MCIDs (and each tagged annotation) back to its element.
 *
 * Two objects cooperate:
 *   - {@link StructTree}: the document-level tree, its elements and the
 *     catalog bookkeeping written by {@link StructTree.finalize};
 *   - {@link PageTagger}: the per-page marked-content state. Renderers call
 *     {@link PageTagger.content} / {@link PageTagger.artifact} before every
 *     drawing call; consecutive calls for the same element extend the open
 *     sequence, a change closes it and opens the next one. Sequences never
 *     nest, and {@link PageTagger.close} runs before any `q` / `Q` the page
 *     pushes so marked content stays properly nested with the graphics state.
 */

import {
  PDFArray,
  PDFDict,
  PDFDocument,
  PDFHexString,
  PDFName,
  PDFNull,
  PDFNumber,
  PDFObject,
  PDFOperator,
  PDFOperatorNames,
  PDFPage,
  PDFRef,
  PDFString,
} from 'pdf-lib';
import type { PageCtx } from '../primitives.js';
import { listEmbeddedFiles, mathmlAssociatedFile, namespaceOf, namespacesArray, registerNamespaces, type Pdf2Namespaces } from './pdf2.js';
import { writeMathMLElems } from './mathmlStructure.js';

/** Standard structure types this backend emits (PDF 1.7 §14.8.4; `Title`
 *  and `FENote` are PDF 2.0's, written in a PDF/UA-2 file, #1995). */
export type StructType =
  | 'Document' | 'Div' | 'P' | 'H1' | 'H2' | 'H3' | 'H4' | 'H5' | 'H6' | 'Title' | 'FENote'
  | 'L' | 'LI' | 'Lbl' | 'LBody' | 'BlockQuote' | 'Figure' | 'Formula'
  | 'Caption' | 'Table' | 'TR' | 'TH' | 'TD' | 'Link' | 'Note' | 'BibEntry' | 'Span' | 'Code'
  | 'TOC' | 'TOCI' | 'Reference'
  | 'Ruby' | 'RB' | 'RT' | 'Warichu' | 'WT' | 'Form';

/** Artifact classes (PDF 1.7 §14.8.2.2). */
export interface ArtifactSpec {
  type?: 'Pagination' | 'Layout' | 'Page' | 'Background';
  subtype?: 'Header' | 'Footer' | 'Watermark';
}

/** Optional element properties. */
export interface StructAttrs {
  /** Alternate description (`/Alt`), required on figures and formulas. */
  alt?: string;
  /** Replacement text (`/ActualText`). */
  actualText?: string;
  /** Expansion of an abbreviation (`/E`, PDF 1.7 §14.9.5): the long form
   *  a glossary abbreviation's short form stands for (#1988). */
  expansion?: string;
  /** Language override (`/Lang`, BCP 47). */
  lang?: string;
  /** Element identifier (`/ID`), listed in the tree's `/IDTree`: a `Note`
   *  carries one (PDF/UA-1). Made unique across the file on write. */
  id?: string;
  /** Attribute dictionaries (`/A`): owner → entries. */
  attributes?: Array<{ owner: 'Layout' | 'List' | 'Table' | 'FENote'; entries: Record<string, PDFObject | number | string> }>;
  /** A formula's MathML (PDF/UA-2, #1995): written as an associated file
   *  of the element (`/AF`, `application/mathml+xml`, `Supplement`), or as
   *  MathML structure elements under it (#1976), as the tree's `mathml`
   *  option says. */
  mathml?: string;
}

/** pdf-lib types operator arguments narrowly, but serialises any
 *  `PDFObject`; a property list (`<< /MCID n >>`) is an ordinary inline
 *  dictionary operand of `BDC`. */
type OperatorArg = Parameters<typeof PDFOperator.of>[1] extends (infer A)[] | undefined ? A : never;
const dictArg = (dict: PDFDict): OperatorArg => dict as unknown as OperatorArg;

type Kid =
  | { kind: 'mcid'; page: PDFPage; mcid: number }
  | { kind: 'elem'; elem: StructElem }
  | { kind: 'objr'; page: PDFPage; annotRef: PDFRef };

export class StructElem {
  readonly kids: Kid[] = [];
  /** The elements this one refers to (`/Ref`, PDF 2.0): a note's citations
   *  and the note they cite, a contents entry's target. */
  readonly refs: StructElem[] = [];
  constructor(
    readonly tree: StructTree,
    readonly type: StructType,
    public parent: StructElem | null,
    readonly attrs: StructAttrs,
    readonly ref: PDFRef,
  ) {}

  /** Create a child element (appended after the kids recorded so far). */
  child(type: StructType, attrs: StructAttrs = {}): StructElem {
    return this.tree.elem(type, this, attrs);
  }
}

/** Per-page marked-content state (see the module header). */
export class PageTagger {
  private open: { elem: StructElem } | { artifact: ArtifactSpec } | null = null;
  private nextMcid = 0;
  /** Elements owning each MCID of the page, by MCID. */
  readonly owners: StructElem[] = [];

  constructor(readonly page: PDFPage, readonly structParents: number) {}

  /** Route the content painted next to `elem`. */
  content(elem: StructElem): void {
    if (this.open && 'elem' in this.open && this.open.elem === elem) return;
    this.close();
    const mcid = this.nextMcid++;
    this.owners[mcid] = elem;
    elem.kids.push({ kind: 'mcid', page: this.page, mcid });
    const props = this.page.doc.context.obj({ MCID: mcid });
    this.page.pushOperators(
      PDFOperator.of(PDFOperatorNames.BeginMarkedContentSequence, [PDFName.of(elem.type), dictArg(props)]),
    );
    this.open = { elem };
  }

  /** Flag the content painted next as an artifact of the given class. */
  artifact(spec: ArtifactSpec = {}): void {
    if (this.open && 'artifact' in this.open
      && this.open.artifact.type === spec.type && this.open.artifact.subtype === spec.subtype) return;
    this.close();
    if (spec.type) {
      const dict: Record<string, PDFObject> = { Type: PDFName.of(spec.type) };
      if (spec.subtype) dict.Subtype = PDFName.of(spec.subtype);
      this.page.pushOperators(
        PDFOperator.of(PDFOperatorNames.BeginMarkedContentSequence, [
          PDFName.of('Artifact'),
          dictArg(this.page.doc.context.obj(dict)),
        ]),
      );
    } else {
      this.page.pushOperators(PDFOperator.of(PDFOperatorNames.BeginMarkedContent, [PDFName.of('Artifact')]));
    }
    this.open = { artifact: spec };
  }

  /** What the open sequence routes content to (an element or an
   *  artifact class), for {@link resume}; null when none is open. */
  get current(): { elem: StructElem } | { artifact: ArtifactSpec } | null {
    return this.open;
  }

  /** Open again what {@link current} returned: after a graphics state is
   *  pushed or popped (which closes marked content, as it must nest in
   *  the state it was opened in), the content painted next goes on in the
   *  same element (under a new MCID) or artifact. */
  resume(state: { elem: StructElem } | { artifact: ArtifactSpec } | null): void {
    if (!state) return;
    if ('elem' in state) this.content(state.elem);
    else this.artifact(state.artifact);
  }

  /** End the open sequence, if any. */
  close(): void {
    if (!this.open) return;
    this.page.pushOperators(PDFOperator.of(PDFOperatorNames.EndMarkedContent));
    this.open = null;
  }

  get mcidCount(): number {
    return this.nextMcid;
  }

  /** The element the content painted now is routed to, if any. */
  get openElem(): StructElem | undefined {
    return this.open && 'elem' in this.open ? this.open.elem : undefined;
  }
}

/** Route the next drawing calls on `ctx` to `elem` (no-op when untagged). */
export function tagContent(ctx: PageCtx, elem: StructElem | undefined): void {
  if (elem) ctx.tags?.content(elem);
}

/** Flag the next drawing calls on `ctx` as an artifact (no-op when untagged). */
export function tagArtifact(ctx: PageCtx, spec?: ArtifactSpec): void {
  ctx.tags?.artifact(spec);
}

export interface StructTreeOptions {
  /** Document title — also written to the XMP `dc:title`. */
  title: string;
  author?: string;
  /** BCP 47 language tag of the document (`/Lang`). */
  lang?: string;
  /** `pdf:Producer` / `xmp:CreatorTool` of the XMP packet. */
  producer: string;
  creatorTool: string;
  /** PDF/UA-2 (ISO 14289-2, #1995): every element in a PDF 2.0
   *  structure namespace (`/NS`), the namespaces listed in the tree root,
   *  `/Ref` and associated files written, and the XMP saying part 2. */
  pdf2?: boolean;
  /** Where each formula's MathML goes in a PDF/UA-2 file
   *  (`pdfGeneration.formulaMathML`, #1976): `'associated'`, an associated
   *  file of its `Formula` (PDF/UA-2 alone or with PDF/A-4f; PDF/A-4 takes
   *  no file that is not itself PDF/A); `'structure'`, MathML structure
   *  elements under it. Absent: nowhere (the `/Alt` only). */
  mathml?: 'associated' | 'structure';
  /** List the MathML files in the `EmbeddedFiles` name tree (PDF/A-4f
   *  requires the tree). */
  listMathMLFiles?: boolean;
  /** The writing mode of the document's text, as the Layout attribute
   *  `WritingMode` of the `Document` element (ISO 32000-1 Table 343), which
   *  every element inherits: `'TbRl'` for vertical text. Absent: the
   *  default, `LrTb`. */
  writingMode?: 'TbRl';
}

function xmlEscape(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

/** XMP packet identifying the file as PDF/UA-1 (PDF/UA-2 with `pdf2`) and
 *  carrying the Dublin Core title / creator / language (PDF/UA-1 §7.1
 *  requires `dc:title`). */
export function buildXmp(opts: StructTreeOptions): string {
  const title = xmlEscape(opts.title);
  const creator = opts.author ? `<dc:creator><rdf:Seq><rdf:li>${xmlEscape(opts.author)}</rdf:li></rdf:Seq></dc:creator>` : '';
  const language = opts.lang ? `<dc:language><rdf:Bag><rdf:li>${xmlEscape(opts.lang)}</rdf:li></rdf:Bag></dc:language>` : '';
  return (
    '<?xpacket begin="﻿" id="W5M0MpCehiHzreSzNTczkc9d"?>\n' +
    '<x:xmpmeta xmlns:x="adobe:ns:meta/">\n' +
    '<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">\n' +
    '<rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/"' +
    ' xmlns:pdf="http://ns.adobe.com/pdf/1.3/" xmlns:xmp="http://ns.adobe.com/xap/1.0/"' +
    ' xmlns:pdfuaid="http://www.aiim.org/pdfua/ns/id/">\n' +
    `<dc:title><rdf:Alt><rdf:li xml:lang="x-default">${title}</rdf:li></rdf:Alt></dc:title>\n` +
    `${creator}${language}` +
    `<pdf:Producer>${xmlEscape(opts.producer)}</pdf:Producer>\n` +
    `<xmp:CreatorTool>${xmlEscape(opts.creatorTool)}</xmp:CreatorTool>\n` +
    (opts.pdf2 ? '<pdfuaid:part>2</pdfuaid:part>\n<pdfuaid:rev>2024</pdfuaid:rev>\n' : '<pdfuaid:part>1</pdfuaid:part>\n') +
    '</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n' +
    '<?xpacket end="w"?>'
  );
}

/** The document's logical structure. Create it before any page is added,
 *  call {@link beginPage} for every page, tag content through the returned
 *  {@link PageTagger}, and {@link finalize} once every page and annotation
 *  exists. */
export class StructTree {
  readonly root: StructElem;
  private readonly elems: StructElem[] = [];
  private readonly pages: PageTagger[] = [];
  private readonly pageTaggers = new Map<PDFPage, PageTagger>();
  private readonly annotParents: Array<{ key: number; elem: StructElem }> = [];
  private nextParentKey = 0;
  /** Incremented whenever {@link dissolve} splices `root.kids` out of order. */
  rootKidsVersion = 0;
  /** The structure namespaces of a PDF/UA-2 file (#1995). */
  private ns?: Pdf2Namespaces;
  /** The associated MathML files written so far, by name. */
  private readonly mathmlFiles: Array<[string, PDFRef]> = [];
  /** A heading of the book was tagged as its `Title` (PDF/UA-2): one per
   *  file, in the first chapter that reads it. */
  titled = false;

  /** The element of each heading block (#2277), by document (its index
   *  among the documents rendered) and block id: what a bookmark of a
   *  PDF/UA-2 file opens. */
  private readonly headingElems = new Map<string, StructElem>();

  /** Record the element `block` (of document `documentIndex`) is tagged
   *  as, when it is a heading. */
  recordHeading(documentIndex: number, blockId: string, elem: StructElem): void {
    const key = `${documentIndex}:${blockId}`;
    if (!this.headingElems.has(key)) this.headingElems.set(key, elem);
  }

  /** The element the heading block `blockId` of document `documentIndex`
   *  was tagged as, if it was tagged and is still part of the tree. */
  headingOfBlock(documentIndex: number, blockId: string): StructElem | undefined {
    const elem = this.headingElems.get(`${documentIndex}:${blockId}`);
    return elem && this.inTree(elem) ? elem : undefined;
  }

  /** The tree is written for PDF/UA-2 (PDF 2.0 tagging, #1995). */
  get pdf2(): boolean {
    return !!this.options.pdf2;
  }

  /** The notes of a PDF/UA-2 file by destination key, and the citations
   *  read before their note. */
  private readonly notes = new Map<string, StructElem>();
  private readonly citations = new Map<string, StructElem[]>();

  /** `a` and `b` refer to each other (`/Ref` both ways). */
  private refer(a: StructElem, b: StructElem): void {
    a.refs.push(b);
    b.refs.push(a);
  }

  /** The `FENote` of the note keyed `key` (PDF/UA-2): it and every
   *  citation of it refer to each other. No-op outside PDF/UA-2. */
  note(key: string, elem: StructElem): void {
    if (!this.ns || this.notes.has(key)) return;
    this.notes.set(key, elem);
    for (const c of this.citations.get(key) ?? []) this.refer(c, elem);
    this.citations.delete(key);
  }

  /** A citation (the `Link` of a note marker) of the note keyed `key`. */
  cite(key: string, elem: StructElem): void {
    if (!this.ns) return;
    const note = this.notes.get(key);
    if (note) {
      if (!note.refs.includes(elem)) this.refer(elem, note);
    } else {
      const list = this.citations.get(key) ?? [];
      if (!list.includes(elem)) list.push(elem);
      this.citations.set(key, list);
    }
  }

  /** `elem` is still part of the tree (not {@link dissolve}d). */
  private inTree(elem: StructElem): boolean {
    return elem === this.root || elem.parent !== null;
  }

  /** The page tagger of `page`, once {@link beginPage} ran for it. */
  taggerOf(page: PDFPage): PageTagger | undefined {
    return this.pageTaggers.get(page);
  }

  /** The element a destination on `page` lands on: the owner of the first
   *  marked content painted from `mcid` on (the block drawn after the
   *  destination was recorded), else the page's first element; with
   *  `heading`, the page's `heading`-th heading when it has that many (an
   *  outline entry, a contents row). The document when the page holds no
   *  element. */
  destinationElem(page: PDFPage, mark: { mcid?: number; heading?: number }): StructElem {
    const tagger = this.taggerOf(page);
    const owners = (tagger?.owners ?? []).filter((o): o is StructElem => !!o && this.inTree(o));
    if (mark.heading !== undefined) {
      const heads = [...new Set(owners.map((o) => headingOf(o)).filter((h): h is StructElem => !!h))];
      const h = heads[Math.min(mark.heading, heads.length - 1)];
      if (h) return h;
    }
    const from = mark.mcid ?? 0;
    const next = tagger?.owners.slice(from).find((o): o is StructElem => !!o && this.inTree(o));
    return next ?? owners[0] ?? this.root;
  }

  constructor(readonly pdfDoc: PDFDocument, readonly options: StructTreeOptions) {
    if (options.pdf2) this.ns = registerNamespaces(pdfDoc.context);
    this.root = this.elem('Document', null, options.writingMode
      ? { attributes: [{ owner: 'Layout', entries: { WritingMode: PDFName.of(options.writingMode) } }] }
      : {});
  }

  /** Create an element under `parent` (`null` only for the root). */
  elem(type: StructType, parent: StructElem | null, attrs: StructAttrs = {}): StructElem {
    const el = new StructElem(this, type, parent, attrs, this.pdfDoc.context.nextRef());
    this.elems.push(el);
    if (parent) parent.kids.push({ kind: 'elem', elem: el });
    return el;
  }

  /** Start tagging a page: assigns its `/StructParents` key and sets
   *  `/Tabs /S` (structure tab order, required once annotations exist). */
  beginPage(page: PDFPage): PageTagger {
    const tagger = new PageTagger(page, this.nextParentKey++);
    this.pages.push(tagger);
    this.pageTaggers.set(page, tagger);
    page.node.set(PDFName.of('StructParents'), PDFNumber.of(tagger.structParents));
    page.node.set(PDFName.of('Tabs'), PDFName.of('S'));
    return tagger;
  }

  /** Register an annotation as a kid (`OBJR`) of `elem`; returns the
   *  `/StructParent` key the annotation dictionary must carry. */
  annotation(elem: StructElem, page: PDFPage, annotRef: PDFRef): number {
    const key = this.nextParentKey++;
    elem.kids.push({ kind: 'objr', page, annotRef });
    this.annotParents.push({ key, elem });
    return key;
  }

  /** Remove `elem` from the tree, handing its kids to its parent in place
   *  (used for a `Link` whose annotation never materialised). */
  dissolve(elem: StructElem): void {
    const parent = elem.parent;
    if (!parent) return;
    const at = parent.kids.findIndex((k) => k.kind === 'elem' && k.elem === elem);
    if (at < 0) return;
    for (const kid of elem.kids) {
      if (kid.kind === 'elem') kid.elem.parent = parent;
      if (kid.kind === 'mcid') {
        const tagger = this.pageTaggers.get(kid.page);
        if (tagger) tagger.owners[kid.mcid] = parent;
      }
    }
    parent.kids.splice(at, 1, ...elem.kids);
    if (parent === this.root) this.rootKidsVersion++;
    elem.kids.length = 0;
    // What referred to the element (a note citing a `Link` that never got
    // its annotation) refers to its parent.
    for (const other of elem.refs) {
      const i = other.refs.indexOf(elem);
      if (i >= 0) other.refs.splice(i, 1, parent);
    }
    parent.refs.push(...elem.refs);
    elem.refs.length = 0;
    elem.parent = null;
    const idx = this.elems.indexOf(elem);
    if (idx >= 0) this.elems.splice(idx, 1);
  }

  private attrDict(owner: string, entries: Record<string, PDFObject | number | string>): PDFDict {
    const ctx = this.pdfDoc.context;
    const dict: Record<string, PDFObject> = { O: PDFName.of(owner) };
    for (const [k, v] of Object.entries(entries)) {
      dict[k] = typeof v === 'number' ? PDFNumber.of(v) : typeof v === 'string' ? PDFName.of(v) : v;
    }
    return ctx.obj(dict);
  }

  private writeElem(el: StructElem): void {
    const ctx = this.pdfDoc.context;
    const dict: Record<string, PDFObject> = {
      Type: PDFName.of('StructElem'),
      S: PDFName.of(el.type),
      P: el.parent ? el.parent.ref : this.structTreeRootRef,
    };
    const kids: PDFObject[] = [];
    let firstPage: PDFPage | undefined;
    for (const kid of el.kids) {
      if (kid.kind === 'elem') {
        kids.push(kid.elem.ref);
      } else if (kid.kind === 'mcid') {
        firstPage ??= kid.page;
        kids.push(ctx.obj({ Type: PDFName.of('MCR'), Pg: kid.page.ref, MCID: PDFNumber.of(kid.mcid) }));
      } else {
        firstPage ??= kid.page;
        kids.push(ctx.obj({ Type: PDFName.of('OBJR'), Pg: kid.page.ref, Obj: kid.annotRef }));
      }
    }
    // The formula's MathML as structure elements (#1976), before the
    // content it reads.
    if (this.ns && el.attrs.mathml && this.options.mathml === 'structure') {
      const math = writeMathMLElems(ctx, el.attrs.mathml, el.ref, this.ns.mathml);
      if (math) kids.unshift(math);
    }
    if (kids.length > 0) dict.K = ctx.obj(kids);
    if (firstPage) dict.Pg = firstPage.ref;
    if (el.attrs.alt !== undefined) dict.Alt = PDFHexString.fromText(el.attrs.alt);
    if (el.attrs.actualText !== undefined) dict.ActualText = PDFHexString.fromText(el.attrs.actualText);
    if (el.attrs.expansion !== undefined) dict.E = PDFHexString.fromText(el.attrs.expansion);
    if (el.attrs.lang !== undefined) dict.Lang = PDFString.of(el.attrs.lang);
    const id = this.elemIds.get(el);
    if (id !== undefined) dict.ID = PDFString.of(id);
    if (this.ns) {
      dict.NS = namespaceOf(el.type, this.ns);
      const refs = [...new Set(el.refs)].filter((r) => r !== el && this.inTree(r));
      if (refs.length > 0) dict.Ref = ctx.obj(refs.map((r) => r.ref));
      if (el.attrs.mathml && this.options.mathml === 'associated') {
        const n = this.mathmlFiles.length + 1;
        const af = mathmlAssociatedFile(ctx, el.attrs.mathml, n);
        this.mathmlFiles.push([`formula-${n}.mml`, af.get(0) as PDFRef]);
        dict.AF = af;
      }
    }
    if (el.attrs.attributes && el.attrs.attributes.length > 0) {
      const dicts = el.attrs.attributes.map((a) => this.attrDict(a.owner, a.entries));
      dict.A = dicts.length === 1 ? dicts[0]! : ctx.obj(dicts);
    }
    ctx.assign(el.ref, ctx.obj(dict));
  }

  private structTreeRootRef!: PDFRef;
  /** The unique `/ID` of each element that asked for one. */
  private readonly elemIds = new Map<StructElem, string>();

  /** A name tree of the element ids (one leaf, keys sorted). */
  private idTree(): PDFRef {
    const ctx = this.pdfDoc.context;
    const pairs = [...this.elemIds].map(([el, id]) => ({ id, ref: el.ref }))
      .sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
    const names = PDFArray.withContext(ctx);
    for (const { id, ref } of pairs) {
      names.push(PDFString.of(id));
      names.push(ref);
    }
    return ctx.register(ctx.obj({ Names: names }));
  }

  /** Write the structure elements, the parent tree, the catalog entries
   *  (`/StructTreeRoot`, `/MarkInfo`, `/Lang`, `/ViewerPreferences`) and the
   *  XMP metadata packet. Closes any sequence still open on a page. */
  finalize(): void {
    const ctx = this.pdfDoc.context;
    for (const tagger of this.pages) tagger.close();

    this.structTreeRootRef = ctx.nextRef();
    // Element ids, unique across the file (a book repeats a chapter's
    // note ids): a repeated one takes a suffix.
    const taken = new Set<string>();
    for (const el of this.elems) {
      const base = el.attrs.id;
      if (base === undefined) continue;
      let id = base;
      for (let n = 2; taken.has(id); n++) id = `${base}-${n}`;
      taken.add(id);
      this.elemIds.set(el, id);
    }
    for (const el of this.elems) this.writeElem(el);
    if (this.options.listMathMLFiles) listEmbeddedFiles(this.pdfDoc, this.mathmlFiles);

    // Parent tree: page keys → array indexed by MCID; annotation keys → element.
    const entries: Array<{ key: number; value: PDFObject }> = [];
    for (const tagger of this.pages) {
      const owners: PDFObject[] = [];
      for (let i = 0; i < tagger.mcidCount; i++) {
        const owner = tagger.owners[i];
        owners.push(owner ? owner.ref : PDFNull);
      }
      entries.push({ key: tagger.structParents, value: ctx.obj(owners) });
    }
    for (const { key, elem } of this.annotParents) entries.push({ key, value: elem.ref });
    entries.sort((a, b) => a.key - b.key);
    const nums = PDFArray.withContext(ctx);
    for (const { key, value } of entries) {
      nums.push(PDFNumber.of(key));
      nums.push(value);
    }
    const parentTreeRef = ctx.register(ctx.obj({ Nums: nums }));

    ctx.assign(this.structTreeRootRef, ctx.obj({
      Type: PDFName.of('StructTreeRoot'),
      K: ctx.obj([this.root.ref]),
      ParentTree: parentTreeRef,
      ParentTreeNextKey: PDFNumber.of(this.nextParentKey),
      ...(this.elemIds.size > 0 ? { IDTree: this.idTree() } : {}),
      ...(this.ns ? { Namespaces: namespacesArray(ctx, this.ns) } : {}),
    }));

    const catalog = this.pdfDoc.catalog;
    catalog.set(PDFName.of('StructTreeRoot'), this.structTreeRootRef);
    catalog.set(PDFName.of('MarkInfo'), ctx.obj({ Marked: true }));
    if (this.options.lang) this.pdfDoc.setLanguage(this.options.lang);
    this.pdfDoc.setTitle(this.options.title, { showInWindowTitleBar: true });
    if (this.options.author) this.pdfDoc.setAuthor(this.options.author);

    const xmp = buildXmp(this.options);
    const metadata = ctx.stream(new TextEncoder().encode(xmp), {
      Type: 'Metadata',
      Subtype: 'XML',
    });
    catalog.set(PDFName.of('Metadata'), ctx.register(metadata));
  }
}

/** The heading (`H1`…`H6`, `Title`) `elem` is or is inside, if any. */
function headingOf(elem: StructElem): StructElem | undefined {
  for (let e: StructElem | null = elem; e; e = e.parent) {
    if (/^H[1-6]$/.test(e.type) || e.type === 'Title') return e;
  }
  return undefined;
}
