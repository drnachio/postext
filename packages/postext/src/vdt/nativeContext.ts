// What a chapter is laid out with besides its text, for the native engine
// (#2805): what it takes from its book, the settings that 1.x gives back
// with its document, and what only the TypeScript engine lays out.
import { composedPages } from '../composed/document.js';
import { continueInPage, continueInTemplate, isModuleTemplate, resolveContinueIn, resolvePageTemplate } from '../composed/templates.js';
import { resolveCalloutStylesConfig } from '../defaults/boxes/calloutStyles.js';
import { chapterConfig, chapterConfigOf } from '../defaults/chapterStyles.js';
import { numberingConfigOf } from '../defaults/resources/numberingScope.js';
import { relinkToPalette } from '../defaults/shared.js';
import { pickExerciseStyle, solutionsOf } from '../defaults/boxes/exercises.js';
import { exerciseSettingsFor, withExerciseStyles } from '../exercises/build.js';
import { exerciseBoxStyles } from '../exercises/styles.js';
import { nativeCitations } from './nativeCitations.js';
import { isMusicReady } from '../music/engine.js';
import { contentHasScore } from '../music/types.js';
import { packagedLayout } from '../knuthPlass/wasm/target.js';
import { extractFrontmatter } from '../parse/frontmatter.js';
import { parseMarkdownMemo, type ContentBlock } from '../parse/index.js';
import type { NativeSession } from '../session/index.js';
import { dimensionToPx } from '../units.js';
import { chapterRuns } from '../pipeline/build/bookChapters.js';
import { codeParseOptions } from '../pipeline/code/codeBlocks.js';
import { resolveAllConfig } from '../pipeline/config.js';
import { withSectionBreakStyle } from '../pipeline/text/sectionBreaks.js';
import type { PostextConfig, PostextContent } from '../types.js';
import type { ResolvedConfig } from './document.js';

/** `book.json` of a session: what the rest of the book gives to a chapter.
 *  Nothing for a document that is a book of its own. */
export function bookContextOf(content: PostextContent, config?: PostextConfig): string | undefined {
  const { outline, continuation } = content;
  const citations = nativeCitations(content, config);
  const glossary = continuation?.glossary;
  const laterPageIds = content.laterPageIds;
  // Source text is staged as separate files so the project reader can
  // reuse it on subsequent opens. Avoid copying the parsed blocks here.
  const storyJumps = continuation?.jumps?.map(j => ({
    target: j.target, targetFrame: j.targetFrame, head: j.head, frame: j.frame, template: j.template,
    fromFrameId: j.fromFrameId, cut: j.cut, fromMark: j.fromMark, chapter: j.chapter, fromChapter: j.fromChapter,
    orderedLevelIndentsPx: j.orderedLevelIndentsPx,
    native: j.native && { ...j.native, source: undefined },
  }));
  return outline || citations || glossary || laterPageIds || storyJumps?.length
    ? JSON.stringify({ outline, citations, glossary, laterPageIds, storyJumps }) : undefined;
}

const blocksOf = (content: PostextContent, resolved: ResolvedConfig): ContentBlock[] =>
  parseMarkdownMemo(extractFrontmatter(content.markdown).content, codeParseOptions(resolved, undefined, content.continuation?.glossary));

/** Whether a story of the chapter may go on in a page of a later one. */
function sendsStories(content: PostextContent, config: PostextConfig | undefined): boolean {
  const later = content.laterPageIds;
  if (!later || !config?.pageTemplates || !content.markdown.includes(':::page')) return false;
  const resolved = resolveAllConfig(chapterConfigOf(config, content.markdown, content.continuation?.part?.style));
  const source = { pageTemplates: resolved.pageTemplates, calloutStyles: resolved.calloutStyles };
  const modules = (resolved.pageTemplates ?? []).map((t) => t.id).filter((id) => isModuleTemplate(resolvePageTemplate(source, id)));
  return composedPages(blocksOf(content, resolved)).some((page) => {
    // Its template, the ones its frames go on in, and the modules.
    const open = [page.template, ...modules];
    const seen = new Set<string>();
    for (let id = open.pop(); id !== undefined; id = open.pop()) {
      if (seen.has(id)) continue;
      seen.add(id);
      for (const frame of resolvePageTemplate(source, id)?.frames ?? []) {
        if (frame.overflow.continueIn === undefined) continue;
        const rule = resolveContinueIn(frame.overflow.continueIn, page.attrs);
        const next = continueInTemplate(rule);
        if (next !== undefined) open.push(next);
        const target = continueInPage(rule)?.page;
        if (target !== undefined && Object.prototype.hasOwnProperty.call(later, target)) return true;
      }
    }
    return false;
  });
}

/** Why the native engine does not lay the document out, in words for a
 *  reader. Nothing for a document that it takes. */
export function nativeObstacle(content: PostextContent, config?: PostextConfig, abilities?: { editingLayout?: boolean; storyJumps?: boolean }): string | undefined {
  if (content.editing && !(abilities?.editingLayout ?? packagedLayout)) return 'the editing layout';
  const jumps = content.continuation?.jumps;
  if (jumps?.some(j => !j.native)) return 'a story that comes from an earlier chapter';
  if (!(abilities?.storyJumps ?? packagedLayout)) {
    if (jumps?.length) return 'a story that comes from an earlier chapter';
    if (sendsStories(content, config)) return 'a story that may go on in a later chapter';
  }
  // A published build can set the rest of the chapter before the
  // optional engraver loads. The empty system and readiness warning
  // come from renderScore, just as on the checkout's default path.
  return !packagedLayout && contentHasScore(content) && !isMusicReady() ? 'scores without the music engine' : undefined;
}

const exercised = new WeakMap<ResolvedConfig, { key: string; config: ResolvedConfig }>();

/** The settings that `buildDocument` gives back with a document: those of
 *  its chapter style and numbering, with the styles that its exercises and
 *  section breaks bring. The same object while they read the same. */
export function documentSettings(session: NativeSession, content: PostextContent, config: PostextConfig | undefined): ResolvedConfig {
  const { markdown, continuation, chapters } = content;
  if (!config) return settingsWith(session, content, config);
  const own = numberingConfigOf(config, markdown, content.metadata, continuation);
  const style = own.chapterStyles?.length && chapters?.length ? chapterRuns(markdown, chapters, own, continuation)[0]?.style : undefined;
  return settingsWith(session, content, chapters?.length ? chapterConfig(own, style) : chapterConfigOf(own, markdown, continuation?.part?.style));
}

/** {@link documentSettings} of a chapter whose style is in `own` already. */
export function settingsWith(session: NativeSession, content: PostextContent, own: PostextConfig | undefined): ResolvedConfig {
  let resolved = resolveAllConfig(own);
  if (resolved.bodyText.sectionBreak?.design === 'ornament') resolved = withSectionBreakStyle(resolved, blocksOf(content, resolved));
  // Match the final three colons of any longer fence in a single pass.
  if (!/:::\s*(?:exercise|solution)/.test(content.markdown)) return resolved;
  // The tree already contains the grids and their geometry. Only the names
  // of the printed styles are needed to attach the viewer's configuration.
  const ids = session.printedExerciseStyles();
  if (ids === null) return resolved;
  const settings = exerciseSettingsFor(resolved);
  resolved = withExerciseStyles(resolved);
  const key = JSON.stringify(ids);
  const held = exercised.get(resolved);
  if (held?.key === key) return held.config;
  const dpi = resolved.page.dpi;
  const size = (dimensionToPx(resolved.bodyText.fontSize, dpi) * 72) / dpi;
  const boxes = ids.length ? ids.flatMap(id => {
    const style = pickExerciseStyle(settings.styles, id);
    const box = solutionsOf(style, settings.exercises).box;
    return exerciseBoxStyles(style, box && resolved.calloutStyles.some(s => s.id === box) ? box : undefined, size);
  }) : exerciseBoxStyles(settings.styles[0]!, undefined, size);
  const styles = resolveCalloutStylesConfig(boxes, resolved.bodyText, resolved.headings, resolved.unorderedLists, own?.locale)
    .map((s) => relinkToPalette(s, own?.colorPalette)).filter((s) => !s.design?.enabled);
  const out = styles.length > 0 ? { ...resolved, calloutStyles: [...resolved.calloutStyles, ...styles] } : resolved;
  exercised.set(resolved, { key, config: out });
  return out;
}
