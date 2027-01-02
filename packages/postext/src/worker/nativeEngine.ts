// The layout worker composes in a Postext session from the font files
// the worker received (#2725). The distribution surfaces a refusal to
// its caller. Only a reference checkout can run the TypeScript layout.
//
// Two documents are open at a time (#2805): the chapter being edited, and
// a second one for background work, so it leaves the editing session intact.

import { SessionLibrary } from '../session/index.js';
import { isSessionModule } from '../session/wasm.js';
import { loadLayoutEngine, resetLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { packagedLayout, packagedLayoutId } from '../knuthPlass/wasm/target.js';
import { baseFontFamily } from '../fonts/figureStyle.js';
import type { PostextConfig, PostextContent } from '../types.js';
import type { VDTDocument } from '../vdt.js';
import { layoutAbilities, missingAbilities, NativeLayout, nativeObstacle, type NativeBuild } from '../vdt/nativeLayout.js';
import { publish, type PublicationInput, type ReaderInput, type PublicationJob } from './print.js';
import { keptFaces } from './fontFiles.js';
import type { FontPayload, NativeDocumentMessage, SessionWasmSource } from './protocol.js';

/** The weight a face is registered with. A variable face (`'100 900'`) is
 *  registered once: the session sets it at the weight of each text. */
function weightOf(weight: string): number {
  const [low, high = low] = weight.trim().split(/\s+/).map((w) => (w === 'bold' ? 700 : Number(w) || 400));
  return Math.min(high!, Math.max(low!, 400));
}

type Face = ReturnType<typeof keptFaces>[number];

/** A document of the engine and the faces it was given, by family. */
interface Desk {
  layout: NativeLayout;
  faces: readonly Face[];
  given: Map<string, Face[]>;
}

let module: WebAssembly.Module | undefined;
let shared = false;
let library: SessionLibrary | undefined;
let editing: Desk | undefined;
let other: Desk | undefined;
/** Why the engine did not start again after it stopped. */
let ended: string | undefined;

/** Whether builds go to the native engine. */
export function nativeEngineOn(): boolean {
  return module !== undefined;
}

/** Receive only a compiled module. A string on the private port is a
 * compilation error reported by the application, never a URL to fetch. */
async function suppliedModule(source?: SessionWasmSource): Promise<WebAssembly.Module | undefined> {
  if (source === undefined || source instanceof WebAssembly.Module) return source;
  if (!(source instanceof MessagePort)) throw new Error('postext: expected a compiled layout module');
  try {
    return await new Promise<WebAssembly.Module>((resolve, reject) => {
      source.onmessage = ({ data }: MessageEvent<unknown>) => {
        if (data instanceof WebAssembly.Module) resolve(data);
        else reject(new Error(typeof data === 'string' ? data : 'postext: invalid layout module'));
      };
      source.onmessageerror = () => reject(new Error('postext: could not receive the layout module'));
    });
  } finally {
    source.close();
  }
}

/** The application owns compilation. A worker can load its own bundled
 * engine or receive a compiled module, never a URL or arbitrary bytes. */
export async function setNativeEngine(input: SessionWasmSource | undefined, packagedId?: string): Promise<void> {
  if (packagedId && packagedId !== packagedLayoutId) throw new Error('postext: stale layout worker');
  const source = await suppliedModule(input);
  const preset = packagedId ? source : undefined;
  if (preset && !isSessionModule(preset)) throw new Error('postext: invalid layout worker module');
  const builtIn = packagedLayout && (source === undefined || preset) ? await loadLayoutEngine(preset) : undefined;
  const next = builtIn?.module ?? source;
  const loaded = builtIn ? new SessionLibrary(builtIn.instance.exports) : next && await SessionLibrary.fromModule(next);
  const missing = loaded ? missingAbilities(loaded) : [];
  if (missing.length > 0) throw new Error(`its module is older than this package (${missing.join(', ')})`);
  editing?.layout.close();
  other?.layout.close();
  begin(loaded);
  module = next;
  shared = builtIn !== undefined;
  refused.clear();
}

function begin(from: SessionLibrary | undefined): void {
  library = from;
  editing = other = sent = ended = undefined;
}

/** A new instance of the module, after a call that did not return: what
 *  the old one held is not to be trusted. */
async function restart(): Promise<void> {
  begin(undefined);
  try {
    library = shared ? new SessionLibrary(resetLayoutEngine(module!).exports) : await SessionLibrary.fromModule(module!);
  } catch (err) {
    ended = `the native engine did not start again: ${messageOf(err)}`;
  }
}

const messageOf = (err: unknown): string => (err instanceof Error ? err.message : String(err));

const sameFile = (a: Face, b: Face): boolean =>
  a === b || a.face.weight === b.face.weight && a.face.style === b.face.style && a.face.unicodeRange === b.face.unicodeRange
    && a.bytes.length === b.bytes.length && a.bytes.every((byte, i) => byte === b.bytes[i]);

/** The faces that the worker holds, by family. The session sets the figures
 *  and the axes of `Lora@onum` from the files of Lora. Of two files of one
 *  face the last sent counts, as for the canvas. */
function facesByFamily(faces: readonly Face[]): Map<string, Face[]> {
  const files = new Map<string, Map<string, Face>>();
  for (const file of faces) {
    const { family, weight, style, unicodeRange } = file.face;
    const base = baseFontFamily(family);
    const own = files.get(base) ?? new Map<string, Face>();
    const key = `${weight}|${style}|${unicodeRange ?? ''}`;
    own.delete(key);
    files.set(base, own.set(key, file));
  }
  return new Map([...files].map(([family, own]) => [family, [...own.values()]]));
}

/** Give a document the faces that came since its last build. Reading them
 *  is slow: all are given again only when one of them left or changed. */
function giveFonts(desk: Desk, publication?: ReaderInput): void {
  const faces = keptFaces();
  if (!publication && faces.length === desk.faces.length && faces.every((f, i) => f === desk.faces[i])) return;
  const wanted = facesByFamily(faces);
  // Only a publication desk receives this grant. Replacing a family
  // removes all its original weights and script ranges from that desk.
  const allowed = new Set(publication?.redistributableFamilies?.map(baseFontFamily));
  const alternatives = facesByFamily((publication?.replacements ?? []).map(({ bytes, weight, family, standIn, ...face }) => {
    if (standIn) {
      // Rust aliases the declared fallback only in the absence of the
      // private family. Never relabel one of its original files as open.
      const declared = publication?.config?.customFonts?.find(f => f.name === family)?.fallback;
      if (declared !== standIn || family === standIn) throw new Error(`Undeclared replacement for ${family}`);
      wanted.delete(baseFontFamily(family));
    }
    return { bytes, face: { ...face, family: standIn ?? family, weight: String(weight) } };
  }));
  for (const [family, files] of alternatives) wanted.set(family, files);
  const held = (family: string): Face[] => desk.given.get(family) ?? [];
  if ([...desk.given].some(([family, given]) => !given.every((file, i) => { const now = wanted.get(family)?.[i]; return now && sameFile(file, now); }))) {
    desk.layout.clearFonts();
    desk.given.clear();
  }
  for (const [family, files] of wanted) {
    for (const { face, bytes } of files.slice(held(family).length)) {
      try {
        desk.layout.registerFont(bytes, {
          family, weight: weightOf(face.weight), italic: isSlanted(face),
          ...(face.unicodeRange ? { unicodeRange: face.unicodeRange } : {}),
          ...(allowed.has(family) ? { redistributable: true } : {}),
        }, face.weight);
      } catch (err) {
        if (stopped(err) || alternatives.has(family)) throw err;
        console.warn('[postext/worker] the native engine does not read the font', family, err);
      }
    }
  }
  desk.given = wanted;
  desk.faces = faces;
}

const isSlanted = (face: Pick<FontPayload, 'style'>): boolean => /italic|oblique/.test(face.style);

/** Whether the module itself stopped (a trap, no memory, no stack). */
const stopped = (err: unknown): boolean => err instanceof WebAssembly.RuntimeError || err instanceof RangeError;

/** The number under which the last document with its changes was sent. */
let sent: number | undefined;

/** What the engine composed and did not take, by document: it is not
 *  composed again for each key while the fonts and the settings stay. */
interface Refusal {
  reason: string;
  config: PostextConfig | undefined;
  faces: readonly Face[];
  /** The families without a file. */
  families?: string[];
  /** The text that stopped the module. */
  markdown?: string;
}

const REFUSALS_KEPT = 64;
const refused = new Map<string, Refusal>();

function refuse(name: string, refusal: Omit<Refusal, 'faces'>): { reason: string } {
  refused.delete(name);
  refused.set(name, { ...refusal, faces: keptFaces() });
  if (refused.size > REFUSALS_KEPT) refused.delete(refused.keys().next().value!);
  return { reason: refusal.reason };
}

function refusalOf(name: string, content: PostextContent, config: PostextConfig | undefined): Refusal | undefined {
  const held = refused.get(name);
  if (!held) return undefined;
  const faces = keptFaces();
  const stays = held.config === config && held.faces.length === faces.length && held.faces.every((f, i) => f === faces[i])
    && (held.markdown === undefined || held.markdown === content.markdown);
  if (stays) return held;
  refused.delete(name);
  return undefined;
}

/** Whether the document `name`, refused for the families it had no file
 *  of, has none of them any more: `families` are those of its text now. */
export function refusalEnded(name: string, families: readonly string[]): boolean {
  const missing = refused.get(name)?.families;
  if (!missing || missing.some((family) => families.some((f) => baseFontFamily(f) === baseFontFamily(family)))) return false;
  refused.delete(name);
  return true;
}

/** How the engine laid a document out: as the bytes of its tree, or, a book
 *  of chapters in several styles, joined. */
export type NativeResult = NativeBuild | { doc: VDTDocument };

/** A build of the native engine, or why it is for the TypeScript one.
 *  `name` tells the document from others in what is remembered of it.
 *  `edited`: a chapter being edited, sent under the number `seq` to a page
 *  that holds the document `have` of it. The build then has only the pages
 *  that changed since that document, when it is the last one sent. */
export async function nativeBuild(name: string, content: PostextContent, config: PostextConfig | undefined, edited?: { seq: number; have: number | undefined }): Promise<NativeResult | { reason: string }> {
  if (!module) return { reason: 'off' };
  const reason = ended ?? nativeObstacle(content, config, library && layoutAbilities(library))
    ?? refusalOf(name, content, config)?.reason;
  if (reason) return { reason };
  for (let again = false; ; again = true) {
    const fresh = !(edited ? editing : other);
    try {
      const build = layOut(content, config, edited);
      // The canvas measures and paints what the page has no file for.
      if (build.missingFonts.length === 0 || packagedLayout) return build;
      return refuse(name, { reason: `fonts without a file: ${build.missingFonts.join(', ')}`, config, families: build.missingFonts });
    } catch (err) {
      if (!stopped(err)) return { reason: messageOf(err) };
      console.error('[postext/worker] the native engine stopped', err);
      await restart();
      if (ended) return { reason: ended };
      // What the document was before may have been at fault, and not it.
      if (fresh || again) return refuse(name, { reason: `the native engine stopped: ${messageOf(err)}`, config, markdown: content.markdown });
    }
  }
}

function layOut(content: PostextContent, config: PostextConfig | undefined, edited: { seq: number; have: number | undefined } | undefined): NativeResult & { missingFonts: string[] } {
  const desk = (edited ? editing : other) ?? { layout: new NativeLayout(library!, { bundledFonts: shared }), faces: [], given: new Map() };
  if (edited) editing = desk;
  else other = desk;
  giveFonts(desk);
  const { layout } = desk;
  const book = layout.book(content, config);
  if (book) return book;
  if (edited && (sent === undefined || edited.have !== sent)) layout.reread();
  const build = layout.build(content, config, { changes: edited !== undefined });
  if (edited) sent = edited.seq;
  return build;
}

// A publication must never replace a document for which the editor holds
// a partial tree. Use the same faces and module on a short-lived handle.
export async function* nativePublish(
  input: PublicationInput, cancelled: () => boolean, composed: Parameters<typeof publish>[4], prepareCover: boolean,
): PublicationJob {
  if (packagedLayout && !module) await setNativeEngine(undefined);
  if (!library || ended) throw new Error(ended ?? 'Publication requires a native session');
  const layout = new NativeLayout(library, { bundledFonts: shared });
  try {
    giveFonts({ layout, faces: [], given: new Map() }, input.format === 'pdf' ? undefined : input);
    return yield* publish(layout, input, shared, cancelled, composed, prepareCover);
  } catch (error) {
    if (stopped(error)) await restart();
    throw error;
  } finally {
    layout.close();
  }
}

let sentConfig: { key: number; config: NativeBuild['config'] } | undefined;

/** The build as it crosses to the page: the bytes the session wrote, and
 *  the resolved settings when they are not the ones last sent. */
export function nativeMessage(build: NativeBuild, base?: number): NativeDocumentMessage {
  const tree = build.tree.buffer as ArrayBuffer;
  const changes = build.partial && base !== undefined ? { base } : {};
  const { faces } = build;
  if (sentConfig?.config === build.config) return { tree, ...changes, configKey: sentConfig.key, faces };
  sentConfig = { key: (sentConfig?.key ?? 0) + 1, config: build.config };
  return { tree, ...changes, configKey: sentConfig.key, config: build.config, faces };
}
