import type { PostextContent, PostextConfig } from '../types.js';
import type { ResolvedConfig, VDTDocument } from '../vdt.js';
import type { FontFaceLike } from '../fonts/faces.js';
import type { BuildPassInfo, BuildProgress, LayoutTapeStats } from '../pipeline/build.js';
import type { CoverPreview, PublicationCover, PublicationInput, PrintReply } from './print.js';
import type { DocumentPatch } from './docPatch.js';

/** Where a build's time went (dev tooling; always attached, cheap). */
export interface BuildStats {
  /** Every placement pass, in build order. */
  passes: BuildPassInfo[];
  /** Wall time of the whole build inside the worker, in ms. */
  totalMs: number;
  /** The document came from the worker's cache (no pass was run). */
  cached?: boolean;
  /** Font families the document's text is set in that the worker could not
   *  find — neither registered with `registerFonts` nor installed — so they
   *  were measured with a fallback font. Absent when every family was there. */
  missingFonts?: string[];
  /** How the text was measured (#1944): from the font files with HarfBuzz,
   *  or with the worker's canvas. */
  measure?: 'harfbuzz' | 'canvas';
  /** With `measure: 'harfbuzz'`: the families of the document the canvas
   *  measured, because no file of them was sent (a system font, a face
   *  sent without its bytes). Absent when every family had its files. */
  measuredByCanvas?: string[];
  /** What a build with tapes (`tapesKey`) took from the build before it:
   *  the block each pass started from, where it rejoined the old layout,
   *  the pages kept and taken. */
  tapes?: LayoutTapeStats;
  /** The engine that laid the document out (#2725). */
  engine?: 'typescript' | 'native';
  /** With the native engine on: why this document was laid out by the
   *  TypeScript one. */
  engineReason?: string;
  /** How much of the document the native engine laid out again after an
   *  edit. Absent for a document it opened anew. */
  reflow?: 'unchanged' | 'paragraph' | 'region' | 'publication';
  /** When the document came as a patch (#1642): the pages that crossed. */
  pagesSent?: number;
}

/** The WASM module of the native engine: its URL, its bytes, or the module. */
export type SessionWasmSource = string | ArrayBuffer | WebAssembly.Module;

/** A document of the native engine as it crosses to the page (#2725). */
export interface NativeDocumentMessage {
  /** The document tree as the session wrote it (`PVDT`). Transferred. */
  tree: ArrayBuffer;
  /** The tree has only the pages that changed since the document of this
   *  number (`haveDoc`), which the page holds. */
  base?: number;
  /** The number of its resolved settings. */
  configKey: number;
  /** Those settings, when the page does not hold them yet. */
  config?: ResolvedConfig;
  /** The faces that the engine had. */
  faces: readonly FontFaceLike[];
}

/** A font face as it crosses to the layout worker. */
export interface FontPayload {
  family: string;
  weight: string;
  style: string;
  unicodeRange?: string;
  /** The `featureSettings` descriptor of a feature family's face (#1237,
   *  `fontFeatureSettings`): `family` is the feature family, the file its
   *  base family's. */
  featureSettings?: string;
  /** The `variationSettings` descriptor of a variation family's face
   *  (#2015, `familyVariationSettings`): `family` is the variation family,
   *  the file its base family's variable font. */
  variationSettings?: string;
  /** Transferred to the worker. Becomes detached on the sender side. */
  buffer: ArrayBuffer;
}

export type RequestMessage =
  | { kind: 'publish'; id: number; input: PublicationInput; prepareCover?: boolean }
  | { kind: 'supplyCover'; id: number; cover?: PublicationCover }
  | {
      kind: 'registerFonts';
      id: number;
      faces: FontPayload[];
    }
  | {
      kind: 'unregisterFonts';
      id: number;
      /** Family names to drop from the worker's face set. All faces whose
       *  family matches are removed from `document.fonts` and from the
       *  internal dedup map, so the next `registerFonts` for the same
       *  family takes effect instead of being deduped. */
      families: string[];
    }
  | {
      kind: 'build';
      id: number;
      content: PostextContent;
      config?: PostextConfig;
      /** The number the client gave the settings it sent (#1813). A
       *  message that names the number of the settings the worker last
       *  received may leave `config` out: the worker lays out with the
       *  object it holds, which for the build is the same settings as in
       *  the build before, already read. */
      configKey?: number;
      /** Fingerprint of `content.resources`. When it matches the list the
       *  worker last received, `content.resources` may be left out and the
       *  worker lays out with the list it already holds — the resources of
       *  a book (hundreds of tables and figures) are the bulk of a build
       *  message and change far less often than the text. */
      resourcesKey?: string;
      /** Fingerprint of everything the document depends on. The worker
       *  keeps the last few documents by it: a build whose key it holds
       *  is answered from the cache, and a finished build is stored under
       *  it. Omit for a document not worth keeping (screen geometry). The
       *  editing option (`content.editing`) is part of the key the worker
       *  keeps a document under: a host need not put it in its own. */
      cacheKey?: string;
      /** False: build (and cache) the document but do not send it back —
       *  warming the cache for a chapter the reader may open next. */
      wantDoc?: boolean;
      /** Experimental (#1640): the document this build is a new state of
       *  (a chapter being edited). The worker keeps what the last build
       *  under this name left (`BuildDocumentOptions.tapes`) and lays this
       *  one out from the page before the edit. One name at a time: a
       *  build under another name starts that document anew. A document
       *  built this way is not kept in the worker's document cache. */
      tapesKey?: string;
      /** With `tapesKey`: the number (`docSeq`) of the document of that
       *  name the client holds. When it is the one the worker last sent,
       *  the answer may come as a patch against it (#1642). */
      haveDoc?: number;
      /** Transfer the finished `VDTDocument` as a zero-copy compact binary
       *  buffer (`compactVdt`, #2408). Defaults to automatic for large docs. */
      compact?: boolean;
    }
  | {
      kind: 'measureWith';
      id: number;
      /** `harfbuzz`: measure from the font files sent with `registerFonts`
       *  (#1944); `canvas`: with the worker's canvas. */
      measure: 'harfbuzz' | 'canvas';
      /** Where HarfBuzz's binary is (a URL, resolved against the page by
       *  the client) or its bytes. */
      harfbuzzWasm?: string | ArrayBuffer;
    }
  | {
      kind: 'useEngine';
      id: number;
      engine: 'typescript' | 'native';
      /** Where the module of the native engine is (a URL, resolved against
       *  the page by the client), its bytes, or the compiled module. */
      sessionWasm?: SessionWasmSource;
      /** Only a module from the same package can also supply the kernels. */
      packagedId?: string;
    }
  | {
      kind: 'cancel';
      /** Id of the in-flight build to cancel. */
      id: number;
    }
  | {
      kind: 'dispose';
    };

export type ResponseMessage =
  | { kind: 'coverRequired'; id: number; preview: CoverPreview }
  | { kind: 'published'; id: number; reply: PrintReply }
  | {
      kind: 'built';
      id: number;
      /** Null when the build asked for no document (`wantDoc: false`), when
       *  the document comes as `patch`, or when transferred as `compactVdt`. */
      doc: VDTDocument | null;
      /** Zero-copy transferred compact `PVDT` binary encoding of the document
       *  (#2408); decoded transparently by the client via `decodeCompactVdt`. */
      compactVdt?: ArrayBuffer;
      /** The document when the native engine laid it out. */
      native?: NativeDocumentMessage;
      stats: BuildStats;
      /** The document as it differs from the one the client said it holds
       *  (`haveDoc`): see `docPatch.ts`. */
      patch?: DocumentPatch;
      /** With `tapesKey`: the number this document goes under, for the
       *  `haveDoc` of the next build. */
      docSeq?: number;
    }
  | {
      kind: 'progress';
      id: number;
      progress: BuildProgress;
    }
  | {
      kind: 'fontsRegistered';
      id: number;
    }
  | {
      kind: 'fontsUnregistered';
      id: number;
    }
  | {
      kind: 'measureSet';
      id: number;
      /** The measure in effect: the canvas when HarfBuzz could not load. */
      measure: 'harfbuzz' | 'canvas';
      /** Why the measure asked for is not the one in effect. */
      reason?: string;
    }
  | {
      kind: 'engineSet';
      id: number;
      /** The engine in effect: the TypeScript one when the native module
       *  could not load. */
      engine: 'typescript' | 'native';
      reason?: string;
    }
  | {
      kind: 'cancelled';
      id: number;
    }
  | {
      kind: 'error';
      id: number;
      message: string;
      stack?: string;
    };
