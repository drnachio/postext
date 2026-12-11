// What the build converted of GitHub-flavoured Markdown in the text
// (#1950): thematic breaks, reference links and autolinks, and the images
// inside running lines it left out.
import type { ContentBlock } from '../../parse/index.js';
import type { ContentWarning } from '../../vdt.js';
import { collectLinkDefinitions, scanGfmLinks } from '../../parse/gfm/links.js';

/** Blocks whose text may hold links and images. */
const TEXT_BLOCKS = new Set<ContentBlock['type']>(['paragraph', 'heading', 'listItem', 'blockquote']);

/** An image written inside a line: `![alt](src)`, outside inline code. */
const INLINE_IMAGE_RE = /!\[(?:[^\]\\]|\\.)*\]\(\s*<?([^)\s>]*)>?(?:\s+(?:"[^"]*"|'[^']*'))?\s*\)/g;

/** The text of `slice` with its inline code blanked (same length). */
function withoutCode(slice: string): string {
  return slice.replace(/(`+)[^`]*?\1/g, (m) => ' '.repeat(m.length));
}

/**
 * The `gfmConverted` warnings of the text's breaks, reference links and
 * autolinks, and a `gfmInlineImage` for each image inside a line, with
 * source ranges in `body` (the text the blocks were parsed from).
 */
export function gfmTextWarnings(body: string, blocks: readonly ContentBlock[]): ContentWarning[] {
  const out: ContentWarning[] = [];
  const defs = collectLinkDefinitions(body).defs;
  for (const b of blocks) {
    if (b.type === 'directive' && b.gfm?.construct === 'break') {
      out.push({ kind: 'gfmConverted', construct: 'break', sourceStart: b.sourceStart, sourceEnd: b.sourceEnd });
      continue;
    }
    if (!TEXT_BLOCKS.has(b.type) || b.sourceEnd <= b.sourceStart) continue;
    const slice = withoutCode(body.slice(b.sourceStart, b.sourceEnd));
    if (slice.includes('<') || slice.includes('[')) {
      for (const h of scanGfmLinks(slice, defs)) {
        out.push({ kind: 'gfmConverted', construct: h.kind, sourceStart: b.sourceStart + h.start, sourceEnd: b.sourceStart + h.end });
      }
    }
    if (slice.includes('![')) {
      INLINE_IMAGE_RE.lastIndex = 0;
      for (let m = INLINE_IMAGE_RE.exec(slice); m; m = INLINE_IMAGE_RE.exec(slice)) {
        if (m.index > 0 && slice[m.index - 1] === '\\') continue;
        out.push({ kind: 'gfmInlineImage', src: m[1] ?? '', sourceStart: b.sourceStart + m.index, sourceEnd: b.sourceStart + m.index + m[0].length });
      }
    }
  }
  return out;
}

type GfmWarning = Extract<ContentWarning, { kind: 'gfmConverted' | 'gfmImageUnresolved' | 'gfmInlineImage' }>;

const CONVERTED: Record<'break' | 'referenceLink' | 'autolink', string> = {
  break: 'A thematic break is set as a section break (bodyText.sectionBreak)',
  referenceLink: 'A reference link is set as a link',
  autolink: 'An autolink is set as a link',
};

/** The English message of a GitHub-flavoured Markdown warning. */
export function gfmWarningText(w: GfmWarning): string {
  if (w.kind === 'gfmImageUnresolved') return `The image "${w.src}" names no picture of the book — it is left out; add the file to the resources`;
  if (w.kind === 'gfmInlineImage') return `The image "${w.src}" stands inside a line of text — it is left out; put it on a line of its own`;
  if (w.construct === 'table') return `A pipe table is set as the table resource "${w.resourceId}"`;
  if (w.construct === 'image') return `An image is set as the picture resource "${w.resourceId}"`;
  return CONVERTED[w.construct];
}
