// The resources GitHub-flavoured Markdown makes (#1950): each pipe table
// the parser read, and each image alone on its line made from the
// resource whose file it names, joined to the document's resources so
// every stage after the parse (numbering, floats, layout, warnings)
// meets them as it meets any other.
import type { ContentBlock } from '../../parse/index.js';
import type { GfmImageInfo } from '../../parse/gfm/types.js';
import type { PostextContent, PostextConfig, Resource } from '../../types.js';
import type { MarkdownFigurePlacement } from '../../types/structure/markdown.js';
import { parseMarkdownMemo } from '../../parse/index.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';
import { resolveAllConfig } from '../config.js';
import { codeParseOptions } from '../code/codeBlocks.js';
import { UNNUMBERED_RESOURCE_TYPE_ID } from '../../defaults/resources/resourceTypes.js';
import { diagramFenceResource } from '../../parse/diagramFence.js';
import { diagramsOf } from '../../defaults/resources/diagrams.js';
import { markdownHasDiagram } from '../../diagrams/index.js';

/** The address an image names, as files are matched: no `./` in front,
 *  no query or fragment, percent-escapes read. */
function normalizeSrc(src: string): string {
  let s = src.trim();
  const cut = s.search(/[?#]/);
  if (cut >= 0) s = s.slice(0, cut);
  try {
    s = decodeURI(s);
  } catch {
    // Left as written.
  }
  return s.replace(/^\.\//, '').replace(/\\/g, '/');
}

/** A file name without its folder and extension. */
function stemOf(path: string): string {
  const name = path.slice(path.lastIndexOf('/') + 1);
  const dot = name.lastIndexOf('.');
  return dot > 0 ? name.slice(0, dot) : name;
}

/**
 * The picture resource an image's address names (#1950), or undefined: a
 * bitmap or SVG resource whose id is the address, whose file is it (its
 * `fileId`, or a `fileId` ending in `/` and the address), or whose id is
 * the file's name without its extension (`pictures/map.png` → `map`, the
 * id the command line and the Sandbox give a picture).
 */
export function imageResourceFor(src: string, resources: readonly Resource[]): Resource | undefined {
  const pictures = resources.filter((r) => (r.kind === 'bitmap' && r.bitmap) || (r.kind === 'svg' && r.svg));
  if (pictures.length === 0) return undefined;
  const path = normalizeSrc(src);
  if (path === '') return undefined;
  const fileOf = (r: Resource) => r.bitmap?.fileId ?? r.svg?.fileId ?? '';
  return pictures.find((r) => r.id === src || r.id === path)
    ?? pictures.find((r) => fileOf(r) === path || fileOf(r).endsWith(`/${path}`))
    ?? pictures.find((r) => r.id === stemOf(path));
}

/** The resource an image alone on its line becomes, from the picture its
 *  address names: with a title, a numbered figure that floats as figures
 *  do, captioned with the title; without one, an unnumbered picture with
 *  no caption, set at `untitled` (`markdown.figurePlacement`, #2431: where
 *  it stands by default). */
function imageResource(info: GfmImageInfo, file: Resource, untitled: MarkdownFigurePlacement): Resource {
  const { caption: _caption, note: _note, placement: _placement, ...picture } = file;
  void _caption; void _note; void _placement;
  return {
    ...picture,
    id: info.id,
    typeId: info.title ? 'figure' : UNNUMBERED_RESOURCE_TYPE_ID,
    ...(info.alt ? { altText: info.alt } : {}),
    ...(info.title ? { caption: info.title } : { placement: { position: untitled } }),
    ...(info.href ? { link: info.href } : {}),
  };
}

const merged = new WeakMap<readonly ContentBlock[], WeakMap<readonly Resource[], Map<string, Resource[]>>>();

/** Where the config sets an untitled image or diagram (#2431). */
export function figurePlacementOf(resolved: { markdown?: { figurePlacement?: MarkdownFigurePlacement } }): MarkdownFigurePlacement {
  return resolved.markdown?.figurePlacement ?? 'here';
}
const NO_RESOURCES: readonly Resource[] = [];

/**
 * `resources` with the resources the parsed `blocks` make from
 * GitHub-flavoured Markdown (see `ParseOptions.gfm`): each pipe table's,
 * and each image's whose address names a picture of `resources` (one that
 * names none makes nothing: `gfmImageUnresolved` reports it). A made
 * resource takes the place of one of the same id. `resources` itself when
 * the blocks make none. `untitled`: where an image without a title and a
 * diagram without a caption are set (`markdown.figurePlacement`, #2431).
 */
export function withGfmResources(blocks: readonly ContentBlock[], resources: readonly Resource[] = NO_RESOURCES, diagramType = 'figure', untitled: MarkdownFigurePlacement = 'here'): Resource[] {
  let byResources = merged.get(blocks);
  const key = untitled === 'here' ? diagramType : `${diagramType}\u0001${untitled}`;
  const hit = byResources?.get(resources)?.get(key);
  if (hit) return hit;
  const made = new Map<string, Resource>();
  for (const b of blocks) {
    // A diagram fence (#1958).
    if (b.diagram) {
      if (!made.has(b.diagram.id)) made.set(b.diagram.id, diagramFenceResource(b.diagram, diagramType, untitled));
      continue;
    }
    const g = b.gfm;
    if (!g || made.has(b.resourceId ?? '')) continue;
    if (g.construct === 'table') made.set(g.resource.id, g.resource);
    else if (g.construct === 'image') {
      const file = imageResourceFor(g.src, resources);
      if (file) made.set(g.id, imageResource(g, file, untitled));
    }
  }
  const out = made.size === 0 ? resources as Resource[] : [...resources.filter((r) => !made.has(r.id)), ...made.values()];
  if (!byResources) merged.set(blocks, (byResources = new WeakMap()));
  let byType = byResources.get(resources);
  if (!byType) byResources.set(resources, (byType = new Map()));
  byType.set(key, out);
  return out;
}

const contents = new WeakMap<PostextContent, PostextContent>();

/**
 * `content` with the resources its GitHub-flavoured Markdown makes (see
 * {@link withGfmResources}), read as the build reads it under `config`;
 * `content` itself when it makes none or `markdown.compat` is `'none'`.
 */
export function gfmContent(content: PostextContent, config?: PostextConfig): PostextContent {
  // Postext Markdown alone still reads diagram fences (#1958).
  if (config?.markdown?.compat === 'none' && (config.diagrams?.enabled === false || !markdownHasDiagram(content.markdown))) return content;
  const hit = contents.get(content);
  if (hit) return hit;
  const resolved = resolveAllConfig(config);
  const blocks = parseMarkdownMemo(extractFrontmatter(content.markdown).content, codeParseOptions(resolved, content.editing, content.continuation?.glossary));
  const resources = withGfmResources(blocks, content.resources, diagramsOf(resolved).resourceType, figurePlacementOf(resolved));
  const out = resources === content.resources || (resources.length === 0 && !content.resources) ? content : { ...content, resources };
  contents.set(content, out);
  return out;
}
