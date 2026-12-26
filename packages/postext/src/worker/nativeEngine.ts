// The native engine inside the layout worker (#2725): with `engine:
// 'native'` a build is laid out in a Postext session, from the font files
// that the worker was sent, and its document leaves the worker as the
// session wrote it. What the session does not take is left to the
// TypeScript engine, and the build says why (`BuildStats.engineReason`).

import { SessionLibrary } from '../session/index.js';
import { baseFontFamily } from '../fonts/figureStyle.js';
import type { PostextConfig, PostextContent } from '../types.js';
import { NativeLayout, nativeObstacle, type NativeBuild } from '../vdt/nativeLayout.js';
import { keptFaces } from './fontFiles.js';
import type { FontPayload, NativeDocumentMessage, SessionWasmSource } from './protocol.js';

/** The weights a face stands for: those of the CSS descriptor, a variable
 *  font's range cut at every hundred. */
function weightsOf(weight: string): { weight: number; axes?: { wght: number } }[] {
  const [low, high] = weight.trim().split(/\s+/).map((w) => (w === 'bold' ? 700 : Number(w) || 400));
  if (high === undefined || high <= low!) return [{ weight: low! }];
  const cuts: number[] = [];
  for (let w = Math.ceil(low! / 100) * 100; w <= high; w += 100) cuts.push(w);
  return cuts.map((w) => ({ weight: w, axes: { wght: w } }));
}

let layout: NativeLayout | undefined;
/** The faces the session was given, to tell when others came or left. */
let given: readonly unknown[] = [];

/** Whether builds go to the native engine. */
export function nativeEngineOn(): boolean {
  return layout !== undefined;
}

async function load(source: SessionWasmSource): Promise<SessionLibrary> {
  if (typeof source !== 'string') return SessionLibrary.fromWasm(source);
  const response = await fetch(source);
  if (!response.ok) throw new Error(`${source}: HTTP ${response.status}`);
  return SessionLibrary.fromWasm(await response.arrayBuffer());
}

/** Lay out with the native engine of the module at `source`, or, without
 *  one, with the TypeScript engine again. */
export async function setNativeEngine(source: SessionWasmSource | undefined): Promise<void> {
  const next = source === undefined ? undefined : new NativeLayout(await load(source));
  layout?.close();
  layout = next;
  given = [];
}

function giveFonts(to: NativeLayout): void {
  const faces = keptFaces();
  if (faces.length === given.length && faces.every((f, i) => f === given[i])) return;
  to.clearFonts();
  const seen = new Set<string>();
  for (const { face, bytes } of faces) {
    // The session sets the figures of `Lora@onum` from the files of Lora.
    const family = baseFontFamily(face.family);
    const key = `${family}|${face.weight}|${face.style}|${face.unicodeRange ?? ''}`;
    if (seen.has(key)) continue;
    seen.add(key);
    for (const cut of weightsOf(face.weight)) {
      try {
        to.registerFont(bytes, { family, ...cut, italic: isSlanted(face) });
      } catch (err) {
        console.warn('[postext/worker] the native engine does not read the font', family, err);
        break;
      }
    }
  }
  given = faces;
}

const isSlanted = (face: Pick<FontPayload, 'style'>): boolean => /italic|oblique/.test(face.style);

/** The number under which the last document with its changes was sent. */
let sent: number | undefined;

/** A build of the native engine, or why it is for the TypeScript one.
 *  `edited`: a chapter being edited, sent under the number `seq` to a page
 *  that holds the document `have` of it. The build then has only the pages
 *  that changed since that document, when it is the last one sent. */
export function nativeBuild(content: PostextContent, config: PostextConfig | undefined, edited?: { seq: number; have: number | undefined }): NativeBuild | { reason: string } {
  if (!layout) return { reason: 'off' };
  const obstacle = nativeObstacle(content, config);
  if (obstacle) return { reason: obstacle };
  try {
    giveFonts(layout);
    if (edited && (sent === undefined || edited.have !== sent)) layout.reread();
    const build = layout.build(content, config, { changes: edited !== undefined });
    if (edited) sent = edited.seq;
    // The canvas measures and paints what the page has no file for.
    return build.missingFonts.length > 0 ? { reason: `fonts: ${build.missingFonts.join(', ')}` } : build;
  } catch (err) {
    return { reason: err instanceof Error ? err.message : String(err) };
  }
}

let sentConfig: { key: number; config: NativeBuild['config'] } | undefined;

/** The build as it crosses to the page: the bytes the session wrote, and
 *  the resolved settings when they are not the ones last sent. */
export function nativeMessage(build: NativeBuild, base?: number): NativeDocumentMessage {
  const tree = build.tree.buffer as ArrayBuffer;
  const changes = build.partial && base !== undefined ? { base } : {};
  if (sentConfig?.config === build.config) return { tree, ...changes, configKey: sentConfig.key };
  sentConfig = { key: (sentConfig?.key ?? 0) + 1, config: build.config };
  return { tree, ...changes, configKey: sentConfig.key, config: build.config };
}
