// Fingerprints of what a `.postext` bundle carries, as its origin stamp
// (`origin.json`) records them and as the Sandbox keeps a chapter's base:
// SHA-256 in lowercase hex, through Web Crypto. A chapter's text is taken
// with its line ends made `\n` and its trailing whitespace left out (as
// `trimEnd()` leaves it), so the same chapter written by another tool
// (the tool that sends the chapters) fingerprints the same.

/** A chapter's text as it is fingerprinted. */
export function normalizeChapterText(markdown: string): string {
  return markdown.replace(/\r\n?/g, '\n').trimEnd();
}

/** SHA-256 of some bytes, in lowercase hex. */
export async function sha256Hex(bytes: Uint8Array | ArrayBuffer): Promise<string> {
  const view = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  // A copy owned by its own buffer (a view over a shared one, or over a
  // SharedArrayBuffer, is not taken everywhere).
  const digest = await crypto.subtle.digest('SHA-256', view.slice());
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

/** A chapter's fingerprint: its normalized text, in UTF-8. */
export function chapterHash(markdown: string): Promise<string> {
  return sha256Hex(new TextEncoder().encode(normalizeChapterText(markdown)));
}

/** JSON with every object's keys sorted, no spaces, nothing escaped that
 *  need not be: how a resource without a file (a table) is fingerprinted. */
export function sortedJson(value: unknown): string {
  const sort = (v: unknown): unknown => {
    if (Array.isArray(v)) return v.map(sort);
    if (!v || typeof v !== 'object') return v;
    const out: Record<string, unknown> = {};
    for (const k of Object.keys(v).sort()) out[k] = sort((v as Record<string, unknown>)[k]);
    return out;
  };
  return JSON.stringify(sort(value));
}

/** Set each chapter's base fingerprint to its text's (in place): a book
 *  just read from a bundle agrees with it. */
export async function setBaseHashes(chapters: { markdown: string; baseHash?: string }[]): Promise<void> {
  await Promise.all(chapters.map(async (c) => {
    c.baseHash = await chapterHash(c.markdown);
  }));
}

/** The fingerprints of chapters' texts as they are now, by id. */
export async function hashesById(chapters: readonly { id: string; markdown: string }[]): Promise<Record<string, string>> {
  const out: Record<string, string> = {};
  await Promise.all(chapters.map(async (c) => {
    out[c.id] = await chapterHash(c.markdown);
  }));
  return out;
}
