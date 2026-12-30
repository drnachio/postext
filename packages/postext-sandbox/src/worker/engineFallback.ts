// The documents that the TypeScript engine laid out while the native one is
// in effect (#2805), and why. The reason goes with the document, so that the
// record of the chapter keeps it, and is noted by who asked for it, because
// exports, covers and other editions leave no record.
import { hashStringWide } from 'postext';

const reasons = new WeakMap<object, string>();

/** Say of `doc` why the native engine did not lay it out, or, without a
 *  reason, that it did. */
export function markEngineFallback(doc: object, reason: string | undefined): void {
  if (reason === undefined) reasons.delete(doc);
  else reasons.set(doc, reason);
}

/** Why the native engine did not lay `doc` out. */
export function engineFallbackOf(doc: object | null | undefined): string | undefined {
  return doc ? reasons.get(doc) : undefined;
}

/** The last build of a text by a client of the layout service. */
export interface NotedFallback {
  client: string;
  /** {@link fallbackText} of the text. */
  text: string;
  reason: string;
}

/** The notes kept: an edit leaves one for each state of the text. */
const NOTES_KEPT = 1000;
const notes = new Map<string, NotedFallback>();
const listeners = new Set<() => void>();
let version = 0;

const changed = (): void => {
  version++;
  for (const listener of [...listeners]) listener();
};

export const fallbackText = (markdown: string): string => hashStringWide(markdown);

/** Note how the last build of `markdown` for `client` went. */
export function noteEngineFallback(client: string, markdown: string, reason: string | undefined): void {
  if (reason === undefined && notes.size === 0) return;
  const text = fallbackText(markdown);
  const key = `${client}|${text}`;
  const before = notes.get(key)?.reason;
  notes.delete(key);
  if (reason !== undefined) {
    notes.set(key, { client, text, reason });
    if (notes.size > NOTES_KEPT) notes.delete(notes.keys().next().value!);
  }
  if (before !== reason) changed();
}

/** The reason noted for `markdown`, whoever asked for it. */
export function fallbackReasonNoted(markdown: string): string | undefined {
  if (notes.size === 0) return undefined;
  const text = fallbackText(markdown);
  return notedEngineFallbacks().filter((note) => note.text === text).at(-1)?.reason;
}

/** Forget the notes of the clients that `of` accepts. */
export function forgetEngineFallbacks(of: (client: string) => boolean = () => true): void {
  let any = false;
  for (const [key, note] of notes) if (of(note.client)) any = notes.delete(key) || any;
  if (any) changed();
}

export function notedEngineFallbacks(): NotedFallback[] {
  return [...notes.values()];
}

/** Changes with the notes. */
export function engineFallbacksVersion(): number {
  return version;
}

export function onEngineFallbacksChange(listener: () => void): () => void {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}
