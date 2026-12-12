// A block inside a container that names its language
// (`:::paragraphs{lang=bg}`, a poem's `:::verse{lang=fr}`): its words are
// divided with that language's dictionary and list of words kept whole
// (#1547), its letters take the forms the font has for it and its short
// words are tied by its rules (#1747). Every caller measures blocks
// through `measureContentBlock`, which runs inside this.
import type { ContentBlock } from '../../../parse/index.js';
import type { VDTLine } from '../../../vdt.js';
import { withHyphenationLanguage } from '../../../hyphenation/hyphenate.js';
import { shapingTagOf } from '../../../hyphenation/locale.js';
import { wordTieLanguageOf } from '../../../knuthPlass/wordTies.js';
import { getMeasureLanguage, withMeasureLanguage } from '../../../measure/canvas.js';
import type { BlockMeasureContext, MeasuredContentBlock } from './types.js';

const passageCtxs = new WeakMap<BlockMeasureContext, Map<string, BlockMeasureContext>>();

/** `ctx` with the word ties of language `lang`: those of the document's
 *  setting, kept together in a passage in a language that ties words
 *  (Cyrillic, Polish, Czech…) of a document whose own language ties
 *  nothing. `ctx` itself when nothing changes. */
function withPassageTies(ctx: BlockMeasureContext, lang: string): BlockMeasureContext {
  const body = ctx.resolved.bodyText;
  const language = wordTieLanguageOf(lang);
  if (language === body.wordTieLanguage) return ctx;
  let byLanguage = passageCtxs.get(ctx);
  if (!byLanguage) passageCtxs.set(ctx, byLanguage = new Map());
  const key = language ?? '';
  let out = byLanguage.get(key);
  if (!out) {
    const { wordTieLanguage: own, ...rest } = body;
    const bodyText = {
      ...rest,
      ...(language !== undefined ? { wordTieLanguage: language } : {}),
      ...(own === undefined && language !== undefined ? { wordTies: 'avoid' as const } : {}),
    };
    out = { ...ctx, resolved: { ...ctx.resolved, bodyText } };
    byLanguage.set(key, out);
  }
  return out;
}

/** `lines` with `lang` on the segments of their text that name none of
 *  their own; copies, the measured lines staying as the cache holds them. */
function inLanguage(lines: VDTLine[], lang: string): VDTLine[] {
  return lines.map((line) => (line.segments?.some((s) => s.kind === 'text' && s.lang === undefined)
    ? { ...line, segments: line.segments.map((s) => (s.kind === 'text' && s.lang === undefined ? { ...s, lang } : s)) }
    : line));
}

/** Measure `block` with `measure` in the language its container names. */
export function measureInPassageLanguage(
  block: ContentBlock,
  ctx: BlockMeasureContext,
  measure: (ctx: BlockMeasureContext) => MeasuredContentBlock | null,
): MeasuredContentBlock | null {
  const lang = block.lang?.trim();
  if (!lang || block.type === 'code') return withHyphenationLanguage(lang || undefined, () => measure(ctx));
  const document = getMeasureLanguage();
  const tag = document === undefined ? undefined : shapingTagOf(lang);
  // Its words are tied by its rules even where it is shaped as the
  // document is (#2012).
  if (tag === document) return withHyphenationLanguage(lang, () => measure(withPassageTies(ctx, lang)));
  const out = withMeasureLanguage(tag, () => withHyphenationLanguage(lang, () => measure(withPassageTies(ctx, lang))));
  if (out) out.measured = { ...out.measured, lines: inLanguage(out.measured.lines, lang) };
  return out;
}
