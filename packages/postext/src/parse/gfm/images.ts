// An image alone on its line (#1950): `![alt](src "title")`, a linked one
// `[![alt](src)](href)` or `![alt][id]` with a definition, read as a
// picture resource set where it stands (with a title, a numbered figure).
import { hashString } from '../../util/stableHash.js';
import { destinationEnd, linkHref } from '../inlineFormatting/links.js';
import type { GfmImageInfo, LinkDefinition } from './types.js';
import { normalizeLinkLabel } from './links.js';

const ID_ATTR_RE = /^\{\s*#([A-Za-z0-9_:.-]+)\s*\}$/;

/** The address and title of a destination (`src`, `<src>`, `src "t"`). */
function readDestination(destination: string): { src: string; title?: string } {
  const d = destination.trim();
  let src: string;
  let rest: string;
  if (d.startsWith('<')) {
    const close = d.indexOf('>');
    src = d.slice(1, close);
    rest = d.slice(close + 1).trim();
  } else {
    const sp = d.search(/\s/);
    src = sp < 0 ? d : d.slice(0, sp);
    rest = sp < 0 ? '' : d.slice(sp).trim();
  }
  const q = /^(["'(])([\s\S]*)[")']$/.exec(rest);
  const title = q ? q[2]!.replace(/\\(.)/g, '$1').trim() : undefined;
  return { src: src.replace(/\\(.)/g, '$1'), ...(title ? { title } : {}) };
}

/** `![alt](dest)` at `from` of `text`: its alt text, destination and end;
 *  undefined when none starts there. */
function imageAt(text: string, from: number): { alt: string; destination: string; end: number } | undefined {
  if (!text.startsWith('![', from)) return undefined;
  let k = from + 2;
  let depth = 1;
  for (; k < text.length; k++) {
    const c = text[k];
    if (c === '\\') { k++; continue; }
    if (c === '[') depth++;
    else if (c === ']' && --depth === 0) break;
  }
  if (k >= text.length || text[k + 1] !== '(') return undefined;
  const end = destinationEnd(text, k + 2);
  if (end < 0) return undefined;
  return { alt: text.slice(from + 2, k), destination: text.slice(k + 2, end - 1), end };
}

/**
 * The image a trimmed line holds alone, or undefined: `![alt](src)`,
 * `![alt](src "title")`, a linked `[![alt](src)](href)`, a reference
 * `![alt][id]` / `![alt][]` whose `id` has a definition, each with an
 * optional `{#id}` after it naming the resource.
 */
export function blockImageOf(trimmed: string, defs: ReadonlyMap<string, LinkDefinition>): GfmImageInfo | undefined {
  if (!trimmed.startsWith('![') && !trimmed.startsWith('[![')) return undefined;
  let line = trimmed;
  let id: string | undefined;
  const attr = /\s*(\{[^{}]*\})$/.exec(line);
  if (attr && ID_ATTR_RE.test(attr[1]!)) {
    id = ID_ATTR_RE.exec(attr[1]!)![1];
    line = line.slice(0, attr.index);
  }
  let href: string | undefined;
  let image: { alt: string; src: string; title?: string } | undefined;
  if (line.startsWith('[![')) {
    const inner = imageAt(line, 1);
    if (!inner || line[inner.end] !== ']' || line[inner.end + 1] !== '(') return undefined;
    const end = destinationEnd(line, inner.end + 2);
    if (end !== line.length) return undefined;
    href = linkHref(line.slice(inner.end + 2, end - 1));
    image = { alt: inner.alt, ...readDestination(inner.destination) };
  } else {
    const ref = /^!\[((?:[^\]\\]|\\.)*)\]\[((?:[^\]\\]|\\.)*)\]$/.exec(line);
    if (ref) {
      const def = defs.get(normalizeLinkLabel(ref[2] === '' ? ref[1]! : ref[2]!));
      if (!def) return undefined;
      image = { alt: ref[1]!, src: def.url, ...(def.title ? { title: def.title } : {}) };
    } else {
      const inner = imageAt(line, 0);
      if (!inner || inner.end !== line.length) return undefined;
      image = { alt: inner.alt, ...readDestination(inner.destination) };
    }
  }
  if (!image.src) return undefined;
  const alt = image.alt.replace(/\\(.)/g, '$1').trim();
  return {
    construct: 'image',
    id: id ?? `gfm-image-${hashString(trimmed)}`,
    src: image.src,
    alt,
    ...(image.title ? { title: image.title } : {}),
    ...(href ? { href } : {}),
  };
}
