// Section breaks (#1950): a thematic break of GitHub-flavoured Markdown
// (`---`, `***`, `___`), which the parser reads as a `space` directive,
// set as `bodyText.sectionBreak` says: blank lines (a `:::space` of
// `lines`), or a centred line holding the ornament, in a paragraph style
// of its own.
import type { ContentBlock } from '../../parse/index.js';
import type { ResolvedConfig } from '../../vdt.js';
import { resolveSectionBreak } from '../../defaults/text/bodyText/resolve.js';
import { resolveParagraphStylesConfig } from '../../defaults/text/paragraphStyles.js';

/** The paragraph style of an ornament: centred, no indent, never divided. */
export const SECTION_BREAK_STYLE_ID = '__postext-section-break';
/** Container ids of the ornaments' `:::paragraphs` (unique in a build). */
const SECTION_BREAK_CONTAINER_BASE = 1_850_000_000;

const memo = new WeakMap<ContentBlock[], WeakMap<object, ContentBlock[]>>();
const styled = new WeakMap<ResolvedConfig, ResolvedConfig>();

/** Whether the blocks hold a section break. */
function hasSectionBreak(blocks: readonly ContentBlock[]): boolean {
  return blocks.some((b) => b.gfm?.construct === 'break');
}

/**
 * The blocks with each section break set as `bodyText.sectionBreak` says
 * (see the module comment); `blocks` itself when they hold none. A blank
 * break keeps its `space` directive, with `lines` set; an ornament becomes
 * a `:::paragraphs` of {@link SECTION_BREAK_STYLE_ID} holding one
 * paragraph, every character of which points at the break's line.
 */
export function sectionBreaksFor(blocks: ContentBlock[], resolved: ResolvedConfig): ContentBlock[] {
  if (!hasSectionBreak(blocks)) return blocks;
  const settings = resolved.bodyText.sectionBreak ?? resolveSectionBreak();
  let byConfig = memo.get(blocks);
  const hit = byConfig?.get(settings);
  if (hit) return hit;
  const out: ContentBlock[] = [];
  let seq = 0;
  for (const b of blocks) {
    if (b.gfm?.construct !== 'break') {
      out.push(b);
      continue;
    }
    if (settings.design === 'space') {
      out.push({ ...b, directiveAttrs: { lines: String(settings.lines) } });
      continue;
    }
    const id = SECTION_BREAK_CONTAINER_BASE + seq++;
    const text = settings.ornament;
    const base = { sourceStart: b.sourceStart, sourceEnd: b.sourceEnd };
    out.push(
      { ...base, type: 'containerStart', text: '', spans: [], containerName: 'paragraphs', containerAttrs: { style: SECTION_BREAK_STYLE_ID }, containerId: id, sourceMap: [] },
      { ...base, type: 'paragraph', text, spans: [{ text, bold: false, italic: false }], sourceMap: new Array<number>(text.length).fill(b.sourceStart), gfm: b.gfm },
      { ...base, type: 'containerEnd', text: '', spans: [], containerName: 'paragraphs', containerId: id, sourceMap: [] },
    );
  }
  if (!byConfig) memo.set(blocks, (byConfig = new WeakMap()));
  byConfig.set(settings, out);
  return out;
}

/** `resolved` with the ornament's paragraph style among its own, when the
 *  blocks set an ornament; `resolved` itself otherwise. */
export function withSectionBreakStyle(resolved: ResolvedConfig, blocks: readonly ContentBlock[]): ResolvedConfig {
  if (resolved.bodyText.sectionBreak?.design !== 'ornament' || !hasSectionBreak(blocks)) return resolved;
  if (resolved.paragraphStyles.some((s) => s.id === SECTION_BREAK_STYLE_ID)) return resolved;
  const hit = styled.get(resolved);
  if (hit) return hit;
  const [style] = resolveParagraphStylesConfig([{
    id: SECTION_BREAK_STYLE_ID,
    name: 'Section break',
    textAlign: 'center',
    indent: { value: 0, unit: 'em' },
    firstLineIndent: { value: 0, unit: 'em' },
    hangingIndent: { value: 0, unit: 'em' },
    hyphenation: false,
  }], resolved.bodyText);
  const out: ResolvedConfig = { ...resolved, paragraphStyles: [...resolved.paragraphStyles, style!] };
  styled.set(resolved, out);
  return out;
}
