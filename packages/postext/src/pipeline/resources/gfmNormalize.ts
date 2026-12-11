// "Normalise to Postext" (#1950): a text written in GitHub-flavoured
// Markdown rewritten once into Postext's own, for an author who goes on
// editing it in Postext. Each pipe table and each image alone on its line
// becomes a `::resource{id="…"}` line and a resource of the book;
// reference links and autolinks become inline links and the definitions
// go. Thematic breaks stay as they are: Postext reads them as section
// breaks (`bodyText.sectionBreak`).
import type { PostextConfig, Resource } from '../../types.js';
import { parseMarkdown } from '../../parse/index.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';
import { collectLinkDefinitions, rewriteGfmLinks } from '../../parse/gfm/links.js';
import { resolveAllConfig } from '../config.js';
import { codeParseOptions } from '../code/codeBlocks.js';
import { imageResourceFor, withGfmResources } from './gfmResources.js';

/** What {@link normalizeGfm} did. */
export interface NormalizedGfm {
  /** The text in Postext Markdown. */
  markdown: string;
  /** The book's resources with the tables and pictures the text made,
   *  each under the id its `::resource` line names. */
  resources: Resource[];
  /** How many tables, images and links were rewritten. */
  tables: number;
  images: number;
  links: number;
  /** The addresses of the images that name no picture of the book: their
   *  lines are left as written. */
  unresolved: string[];
}

/** An id like `base-1` that no resource of `taken` has, taken. */
function freshId(base: string, taken: Set<string>): string {
  for (let n = 1; ; n++) {
    const id = `${base}-${n}`;
    if (!taken.has(id)) {
      taken.add(id);
      return id;
    }
  }
}

/**
 * `markdown` (one chapter, its front matter kept) rewritten in Postext's
 * own Markdown, with the resources it now names (see the module comment).
 * A table or picture given an id (`Table: … {#tbl}`, `![…](…){#fig}`)
 * keeps it; the others are named `table-N` and `figure-N` (or `image-N`
 * with no caption), ids no resource of `resources` has. An image whose
 * address names no picture of `resources` is left as written and listed
 * in `unresolved`. `config` decides how fences are read, as in the build.
 */
export function normalizeGfm(markdown: string, resources: readonly Resource[] = [], config?: PostextConfig): NormalizedGfm {
  const fm = extractFrontmatter(markdown);
  const body = fm.content;
  const options = { ...codeParseOptions(resolveAllConfig(config ? { ...config, markdown: { compat: 'gfm' } } : undefined)), gfm: true };
  const blocks = parseMarkdown(body, options);
  const made = withGfmResources(blocks, resources);
  const madeById = new Map(made.map((r) => [r.id, r]));
  const taken = new Set(resources.map((r) => r.id));
  const out: Resource[] = [...resources];
  const edits: Array<{ start: number; end: number; text: string }> = [];
  let tables = 0;
  let images = 0;
  let links = 0;
  const unresolved: string[] = [];
  const defs = collectLinkDefinitions(body);
  for (const b of blocks) {
    const g = b.gfm;
    if (g?.construct === 'table' || g?.construct === 'image') {
      const resource = madeById.get(b.resourceId ?? '');
      if (!resource || (g.construct === 'image' && !imageResourceFor(g.src, resources))) {
        if (g.construct === 'image') unresolved.push(g.src);
        continue;
      }
      const explicit = !b.resourceId!.startsWith('gfm-');
      const id = explicit && !taken.has(b.resourceId!)
        ? (taken.add(b.resourceId!), b.resourceId!)
        : freshId(g.construct === 'table' ? 'table' : resource.caption ? 'figure' : 'image', taken);
      out.push({ ...resource, id });
      edits.push({ start: b.sourceStart, end: b.sourceEnd, text: `::resource{id="${id}"}` });
      if (g.construct === 'table') tables++;
      else images++;
      continue;
    }
    if (b.type !== 'paragraph' && b.type !== 'heading' && b.type !== 'listItem' && b.type !== 'blockquote') continue;
    const slice = body.slice(b.sourceStart, b.sourceEnd);
    const rewritten = rewriteGfmLinks(slice, defs.defs);
    if (rewritten.hits.length === 0) continue;
    links += rewritten.hits.length;
    edits.push({ start: b.sourceStart, end: b.sourceEnd, text: rewritten.text });
  }
  // The definitions go once every link that used them is inline.
  if (defs.lines.size > 0) {
    const lineStarts = [0];
    for (let k = 0; k < body.length; k++) if (body[k] === '\n') lineStarts.push(k + 1);
    for (const line of defs.lines) {
      const start = lineStarts[line]!;
      const next = lineStarts[line + 1];
      edits.push({ start, end: next ?? body.length, text: '' });
    }
  }
  edits.sort((a, b) => b.start - a.start);
  let text = body;
  for (const e of edits) text = text.slice(0, e.start) + e.text + text.slice(e.end);
  // No run of more than one blank line where definitions were taken out.
  if (defs.lines.size > 0) {
    text = text.replace(/\n{3,}/g, '\n\n');
    let end = text.length;
    while (end > 0 && text[end - 1] === '\n') end--;
    if (end < text.length) text = `${text.slice(0, end)}\n`;
  }
  return {
    markdown: markdown.slice(0, fm.contentOffset) + text,
    resources: out,
    tables,
    images,
    links,
    unresolved,
  };
}
