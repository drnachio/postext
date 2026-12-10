/**
 * Embedding the site (the Sandbox above all) in another site's frame (#1938).
 *
 * `?embed=1` (also `?embed`, `?embed=true`) marks an embedded visit: the
 * cookie banner stays hidden, nothing is written for consent and page views
 * are not counted. The mark is kept in the frame's session storage, so a
 * client navigation inside the frame (which drops the query) keeps it.
 * `?embed=0` clears it.
 */

const EMBED_PARAM = "embed";
const EMBED_STORAGE_KEY = "postext_embed";

let memoryEmbed: boolean | undefined;

/** Reads an `embed` query value: present and not `0`/`false`/`no`/`off`. */
export function embedFromSearch(search: string): boolean | null {
  const params = new URLSearchParams(search);
  if (!params.has(EMBED_PARAM)) return null;
  const value = (params.get(EMBED_PARAM) ?? "").trim().toLowerCase();
  return !["0", "false", "no", "off"].includes(value);
}

/** True when this page runs inside another page's frame. */
export function isFramed(): boolean {
  if (typeof window === "undefined") return false;
  try {
    return window.self !== window.top;
  } catch {
    // A cross-origin parent throws on access: that is a frame too.
    return true;
  }
}

/** True for an embedded visit (see the module note). Client only. */
export function isEmbedded(): boolean {
  if (typeof window === "undefined") return false;
  const fromUrl = embedFromSearch(window.location.search);
  if (fromUrl !== null) {
    memoryEmbed = fromUrl;
    try {
      if (fromUrl) window.sessionStorage.setItem(EMBED_STORAGE_KEY, "1");
      else window.sessionStorage.removeItem(EMBED_STORAGE_KEY);
    } catch {
      // Storage blocked: the module value carries it for this load.
    }
    return fromUrl;
  }
  if (memoryEmbed !== undefined) return memoryEmbed;
  try {
    memoryEmbed = window.sessionStorage.getItem(EMBED_STORAGE_KEY) === "1";
  } catch {
    memoryEmbed = false;
  }
  return memoryEmbed;
}
