import type { InlineSpan } from '../parse/index.js';
import type { MeasuredBlock, MeasurementCache, MeasureBlockOptions } from './types.js';
import { measureBlock } from './plain.js';
import { measureRichBlock, measureRichSnippet } from './rich.js';
import { hyphenationDictionaryKey, getHyphenationRulesKey, hyphenationLimitsId } from '../hyphenation/hyphenate.js';
import { hasCJK } from './cjk/cjk.js';
import { getCjkLineBreak } from './cjk/cjkClasses.js';
import { getMeasureRegion, getMeasureUprightDigits, getMeasureWritingMode } from './vertical.js';
import { cjkCompositionKey, getCjkComposition } from './cjk/cjkPunctuation.js';
import { getMeasureArabicNumbers, getMeasureDirection } from './rtl/bidiLines.js';
import { evictionsSince, measurementGeneration, measureLanguageKey } from './canvas.js';
import { scriptContextKey } from './script.js';
import { getSlashBreaks } from './breakRules.js';
import { wordListGeneration, wordListScriptOf } from './wordLists/index.js';
import { perfNow, perfTap } from '../util/perfTap.js';

/** Options that change a block's lines, joined into its cache key. The
 *  active hyphenation dictionary is one: soft hyphens (and the syllables an
 *  overlong word is divided at) depend on it, and on the document's own
 *  limits (`hyphenation.leftMin` and the like), which join the key only
 *  when set. So is a right-to-left base
 *  direction (`MeasureBlockOptions.direction`, else the build's), which
 *  joins the key only when set, so every left-to-right key is unchanged;
 *  and the Arabic reading of leading numbers (#665), in the documents
 *  that have it; and the script a word with no letter falls back on
 *  (#725), in the documents whose language is not written in Latin
 *  letters or that switch the rule off; and the breaks after a slash
 *  (#1164), in the documents that switch them off. A looseness of 0 is
 *  keyed as none: every breaker reads an unset one as 0, and column
 *  balancing asks for the paragraph's own optimum that way (#1842: it was
 *  broken again on every ask, though the cache held it). */
interface MemoizedOptions {
  mid: string;
  extra: string;
  steps: string;
  rtl: boolean;
  arabicNums: boolean;
  scriptCtx: string;
  langKey: string;
  dictKey: string;
  limitsId: number;
  rulesKey: string;
  slashBreaks: boolean;
  fullKey: string;
}

const memoizedOptions = new WeakMap<MeasureBlockOptions, MemoizedOptions>();
const defaultOptionsMemo: MemoizedOptions = {
  mid: '\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00',
  extra: '',
  steps: '',
  rtl: false,
  arabicNums: false,
  scriptCtx: '',
  langKey: '',
  dictKey: '',
  limitsId: 0,
  rulesKey: '',
  slashBreaks: true,
  fullKey: '',
};

function optionsMidPart(options: MeasureBlockOptions): string {
  return `${options.textAlign ?? ''}\x00${options.hyphenate ?? ''}\x00${options.firstLineIndentPx ?? ''}\x00${options.hangingIndent ?? ''}\x00${options.optimal ?? ''}\x00${options.maxStretchRatio ?? ''}\x00${options.minShrinkRatio ?? ''}\x00${options.runtPenalty ?? ''}\x00${options.runtMinCharacters ?? ''}\x00${options.looseness || ''}\x00${options.letterSpacingPx ?? ''}\x00${options.hyphenationZonePx ?? ''}\x00`;
}

function optionsExtraPart(options: MeasureBlockOptions): string {
  let key = '';
  if (options.justifyTrackingPx) key += `\x00${options.justifyTrackingPx}`;
  if (options.wordSpacingPx) key += `\x00ws${options.wordSpacingPx}`;
  if (options.runtGraded) key += '\x00rg';
  if (options.justifyForcedBreaks) key += '\x00jb';
  if (options.stacks) key += `\x00st${options.stacks.minChars}:${options.stacks.demerits}`;
  if (options.spaceBreaks) key += `\x00sb${options.spaceBreaks.citations}:${options.spaceBreaks.operators}${options.spaceBreaks.ties ? `:${options.spaceBreaks.ties}${options.spaceBreaks.tieLanguage}` : ''}`;
  if (options.ladders) key += `\x00hl${options.ladders.maxRun}:${options.ladders.demerits}`;
  if (options.lastWordDemerits) key += `\x00lw${options.lastWordDemerits}`;
  if (options.extraHyphenPenalty) key += `\x00fh${options.extraHyphenPenalty}`;
  if (options.labelColumnPx !== undefined) key += `\x00lc${options.labelColumnPx}`;
  if (options.labelLength) key += `\x00ll${options.labelLength}`;
  if (options.numberSeams?.length) key += `\x00ns${options.numberSeams.join(',')}`;
  if (options.avoidHyphenAtLines?.length) key += `\x00ah${options.avoidHyphenAtLines.join(',')}`;
  if (options.kashida) key += `\x00k${options.kashida.patterns}:${options.kashida.perWord}:${options.kashida.maxLengthPx}`;
  if (options.lineIndentsPx?.length) key += `\x00li${options.lineIndentsPx.join(',')}`;
  if (options.tabs) key += `\x00tb${JSON.stringify(options.tabs)}`;
  return key;
}

/** Precompute the option-only parts of `optionsKey` for an immutable
 *  `MeasureBlockOptions` object reused across many blocks (#2228). */
export function memoizeMeasureOptions<T extends MeasureBlockOptions>(options: T): T {
  if (!memoizedOptions.has(options)) {
    memoizedOptions.set(options, {
      mid: optionsMidPart(options),
      extra: optionsExtraPart(options),
      steps: options.restWidths?.length || options.lineInsets?.length ? stepsKey(options) : '',
      rtl: false,
      arabicNums: false,
      scriptCtx: '',
      langKey: '',
      dictKey: '',
      limitsId: 0,
      rulesKey: '',
      slashBreaks: true,
      fullKey: '',
    });
  }
  return options;
}

function optionsKey(options: MeasureBlockOptions | undefined): string {
  const rtl = (options?.direction ?? getMeasureDirection()) === 'rtl';
  const arabicNums = getMeasureArabicNumbers();
  const scriptCtx = scriptContextKey();
  const langKey = measureLanguageKey();
  const dictKey = hyphenationDictionaryKey();
  const limitsId = hyphenationLimitsId();
  const rulesKey = hyphenationRulesKey();
  const slashBreaks = getSlashBreaks();
  if (options !== undefined) {
    const memo = memoizedOptions.get(options);
    if (memo !== undefined) {
      if (
        memo.fullKey !== ''
        && memo.rtl === rtl
        && memo.arabicNums === arabicNums
        && memo.scriptCtx === scriptCtx
        && memo.langKey === langKey
        && memo.dictKey === dictKey
        && memo.limitsId === limitsId
        && memo.rulesKey === rulesKey
        && memo.slashBreaks === slashBreaks
      ) {
        return memo.fullKey;
      }
      const full = (rtl ? 'rtl\x00' : '')
        + (arabicNums ? 'an\x00' : '')
        + scriptCtx
        + langKey
        + memo.mid
        + dictKey
        + (limitsId ? `\x00dl${limitsId}` : '')
        + memo.extra
        + rulesKey
        + (!slashBreaks ? '\x00s/' : '')
        + memo.steps;
      memo.rtl = rtl;
      memo.arabicNums = arabicNums;
      memo.scriptCtx = scriptCtx;
      memo.langKey = langKey;
      memo.dictKey = dictKey;
      memo.limitsId = limitsId;
      memo.rulesKey = rulesKey;
      memo.slashBreaks = slashBreaks;
      memo.fullKey = full;
      return full;
    }
  }
  if (options === undefined) {
    if (
      defaultOptionsMemo.fullKey !== ''
      && defaultOptionsMemo.rtl === rtl
      && defaultOptionsMemo.arabicNums === arabicNums
      && defaultOptionsMemo.scriptCtx === scriptCtx
      && defaultOptionsMemo.langKey === langKey
      && defaultOptionsMemo.dictKey === dictKey
      && defaultOptionsMemo.limitsId === limitsId
      && defaultOptionsMemo.rulesKey === rulesKey
      && defaultOptionsMemo.slashBreaks === slashBreaks
    ) {
      return defaultOptionsMemo.fullKey;
    }
    const full = (rtl ? 'rtl\x00' : '')
      + (arabicNums ? 'an\x00' : '')
      + scriptCtx
      + langKey
      + defaultOptionsMemo.mid
      + dictKey
      + (limitsId ? `\x00dl${limitsId}` : '')
      + rulesKey
      + (!slashBreaks ? '\x00s/' : '');
    defaultOptionsMemo.rtl = rtl;
    defaultOptionsMemo.arabicNums = arabicNums;
    defaultOptionsMemo.scriptCtx = scriptCtx;
    defaultOptionsMemo.langKey = langKey;
    defaultOptionsMemo.dictKey = dictKey;
    defaultOptionsMemo.limitsId = limitsId;
    defaultOptionsMemo.rulesKey = rulesKey;
    defaultOptionsMemo.slashBreaks = slashBreaks;
    defaultOptionsMemo.fullKey = full;
    return full;
  }
  let key = (rtl ? 'rtl\x00' : '')
    + (arabicNums ? 'an\x00' : '')
    + scriptCtx
    + langKey;
  key += optionsMidPart(options) + dictKey;
  if (limitsId) key += `\x00dl${limitsId}`;
  key += optionsExtraPart(options) + rulesKey;
  if (!slashBreaks) key += '\x00s/';
  if (options.restWidths?.length || options.lineInsets?.length) key += stepsKey(options);
  return key;
}

/** The measures a paragraph changes to part of the way down
 *  (`restWidths`) and the lines it sets short beside a picture
 *  (`lineInsets`, #627): what a composed frame and a box give the text
 *  that runs round what stands in them. They join the key only when set,
 *  so every other key is unchanged (#1824: a page of frames broke such a
 *  paragraph anew on every key). */
function stepsKey(options: MeasureBlockOptions | undefined): string {
  const widths = options?.restWidths?.length ? `\x00rw${options.restWidths.map((s) => `${s.fromLine}:${s.maxWidthPx}`).join(',')}` : '';
  const insets = options?.lineInsets?.length ? `\x00in${options.lineInsets.map((s) => `${s.fromLine}:${s.toLine ?? ''}:${s.startInsetPx}:${s.endInsetPx}`).join(',')}` : '';
  return widths + insets;
}

/** The document's hyphenation rules (#699: words kept whole, capitalised
 *  words, cited names), joined to the key only when one is set, so every key
 *  of a document without rules is unchanged. */
function hyphenationRulesKey(): string {
  const key = getHyphenationRulesKey();
  return key === '' ? '' : `\x00hr${key}`;
}

/** Single-pass scan for both CJK (`bit 1`) and word-list scripts (`bit 2`),
 *  matching `(hasCJK(text) ? 1 : 0) | (hasWordListScript(text) ? 2 : 0)`
 *  bit-for-bit without scanning the text twice. */
function scanCjkAndWordList(text: string): number {
  let mask = 0;
  let checkedSurrogateCjk = false;
  for (let i = 0, len = text.length; i < len; i++) {
    const c = text.charCodeAt(i);
    if (c < 0x0E01) continue;
    if ((mask & 1) === 0 && c >= 0x1100) {
      if (
        (c >= 0x4E00 && c <= 0x9FFF)
        || c <= 0x11FF
        || (c >= 0x2E80 && c <= 0x4DBF && (c <= 0x2FDF || (c >= 0x2FF0 && c <= 0x3370) || (c >= 0x337B && c <= 0x337F) || (c >= 0x33E0 && c <= 0x33FE) || c >= 0x3400))
        || (c >= 0xA960 && (c <= 0xA97F || (c >= 0xAC00 && c <= 0xD7FF) || (c >= 0xF900 && c <= 0xFAFF) || (c >= 0xFE10 && c <= 0xFE1F) || (c >= 0xFE30 && c <= 0xFE6F) || (c >= 0xFF00 && c <= 0xFFEF)))
      ) {
        mask |= 1;
        if (mask === 3) return 3;
      } else if (c >= 0xD800 && c <= 0xDBFF && !checkedSurrogateCjk) {
        checkedSurrogateCjk = true;
        if (hasCJK(text)) {
          mask |= 1;
          if (mask === 3) return 3;
        }
      }
    }
    if ((mask & 2) === 0 && (c <= 0x17DD || (c >= 0xA9E0 && c <= 0xAA7F)) && wordListScriptOf(c) !== undefined) {
      mask |= 2;
      if (mask === 3) return 3;
    }
  }
  return mask;
}

/** The CJK line-break level and composition (punctuation widths, hanging,
 *  the Han–Latin space), joined to the key of a text that holds CJK only,
 *  so every other key is unchanged; and the vertical writing mode (with the
 *  region whose cells it measures), which gives every character that stands
 *  in a cell its cell (`verticalTextWidth`) — CJK or not. */
function cjkKey(hasCjk: boolean, options: MeasureBlockOptions | undefined): string {
  const vertical = (options?.writingMode ?? getMeasureWritingMode()) === 'vertical-rl';
  if (!hasCjk) {
    if (!vertical) return '';
    // Short numbers set in one cell (`cjk.uprightDigits`) join the key only
    // when they are not the default two digits.
    const digits = getMeasureUprightDigits();
    return `\x00:v:${getMeasureRegion()}${digits !== 2 ? `:d${digits}` : ''}`;
  }
  const digits = getMeasureUprightDigits();
  const v = vertical ? `:v:${getMeasureRegion()}${digits !== 2 ? `:d${digits}` : ''}` : '';
  // A paragraph's own word-break rule joins the key only when it sets one.
  const wb = options?.cjkWordBreak !== undefined ? `:w${options.cjkWordBreak}` : '';
  return `\x00cjk:${options?.cjkLineBreak ?? getCjkLineBreak()}:${cjkCompositionKey(options?.cjkComposition ?? getCjkComposition())}${wb}${v}`;
}

function buildPlainCacheKey(
  text: string,
  font: string,
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
): string {
  const flags = scanCjkAndWordList(text);
  return `${text}\x00${font}\x00${maxWidthPx}\x00${lineHeightPx}\x00${optionsKey(options)}${cjkKey((flags & 1) !== 0, options)}${(flags & 2) !== 0 ? `\x00wl${wordListGeneration()}` : ''}`;
}

/** The struck-through ranges of a chip's word (`~~…~~`), which draw lines
 *  on the measured chip; empty when it has none. */
function strikeKey(s: InlineSpan): string {
  const ranges = s.links?.filter((l) => l.strike || l.underline);
  return ranges && ranges.length > 0 ? `~st${ranges.map((l) => `${l.start}-${l.end}:${l.strike ? l.strike.id : `u${l.underline!.id}`}`).join(',')}` : '';
}

/** A chip is one placeholder char in the span text: its words and resolved
 *  box decide its measure, so they join the key. */
function chipCacheKey(chip: NonNullable<InlineSpan['chip']>): string {
  const words = chip.spans.map((s) => `${s.text}~${s.bold}~${s.italic}~${s.script ?? ''}${s.smallCaps ? '~sc' : ''}${s.textFace ? '~tf' : ''}${strikeKey(s)}${s.ruby ? `~r${s.ruby.id}:${s.ruby.text}${s.ruby.group ? 'g' : ''}${s.ruby.position ?? ''}` : ''}`).join('~');
  // An exercise's blank (#1227): its width text, that it is a blank and
  // the slot it answers ride on the measured chip.
  const exercise = chip.widthText !== undefined || chip.blank || chip.exercise || chip.upright
    ? `|ex:${chip.widthText ?? ''}${chip.blank ? `~b~${chip.blankLabel ?? ''}` : ''}${chip.exercise ? `~${chip.exercise.ex}:${chip.exercise.slot}` : ''}${chip.upright ? '~up' : ''}`
    : '';
  return `|chip:${words}|${chip.box ? JSON.stringify(chip.box) : ''}${chip.joinNext ? '|jn' : ''}${exercise}${chip.field ? `|f:${JSON.stringify(chip.field)}` : ''}`;
}

/** A formula is one placeholder char in the span text too: its TeX decides
 *  what is painted, and its render's size (which follows the maths font
 *  scale, or is a placeholder's before the engine is ready) its measure. */
function mathCacheKey(span: InlineSpan): string {
  const render = span.mathRender;
  // With the book's macros (#1959) the render's TeX is the expanded one.
  return `|m:${JSON.stringify([span.math!.tex, render?.tex, render?.displayMode, render?.widthPx,
    render?.heightPx, render?.ascentPx, render?.depthPx, render?.scale])}`;
}

/** The Chinese and Japanese annotations of a span (#193–#195, #421, #430):
 *  marks set on the same text change its segments, a reading or a note its
 *  measure. A directional isolate (#367) changes the order of its line.
 *  Empty for a span without any, so its key is unchanged. */
function annotationCacheKey(s: InlineSpan): string {
  if (!s.emphasisMark && s.properName === undefined && !s.bookTitle && !s.ruby && !s.warichu && !s.inserted && !s.direction && !s.sideline && !s.kunten && !s.charStyle) return '';
  let key = '';
  if (s.emphasisMark) key += `|em:${s.emphasisMark.style ?? ''}:${s.emphasisMark.fill ?? ''}:${s.emphasisMark.position ?? ''}`;
  if (s.properName !== undefined) key += `|pn:${s.properName}`;
  if (s.bookTitle) key += `|bt:${s.bookTitle.id}.${s.bookTitle.depth}`;
  if (s.ruby) {
    const r = s.ruby;
    key += `|rb:${r.text}|${r.group ? 'g' : 'm'}|${r.position ?? ''}|${r.fontString ?? ''}|${r.color ?? ''}|${r.id}`;
    // The Japanese rules (#422): absent on other rubies, whose key stays.
    if (r.jukugo || r.mono || r.align || r.overhang || r.fullKana) key += `|${r.jukugo ? 'j' : ''}${r.mono ? 'o' : ''}:${r.align ?? ''}:${r.overhang ?? ''}:${r.fullKana ? 'f' : ''}`;
  }
  if (s.warichu) key += `|wc:${s.warichu.id}|${s.warichu.fontString ?? ''}|${s.warichu.open ?? ''}|${s.warichu.close ?? ''}|${s.warichu.color ?? ''}`;
  if (s.inserted) key += '|ins';
  for (let d = s.direction; d; d = d.outer) key += `|dir:${d.dir}${d.id}${d.lang ? `:${d.lang}` : ''}`;
  if (s.sideline) key += `|sl:${s.sideline.id}:${s.sideline.style ?? ''}:${s.sideline.position ?? ''}`;
  // A character style: its run (the decorations it gets) and the face it
  // sets the text in.
  if (s.charStyle) key += `|cs:${s.charStyle.id}:${s.charStyle.style}:${s.charStyle.look ? JSON.stringify(s.charStyle.look) : ''}`;
  if (s.kunten) key += `|kt:${s.kunten.id}:${s.kunten.kaeri ?? ''}:${s.kunten.okuri ?? ''}:${s.kunten.tate ? 't' : ''}:${s.kunten.fontString ?? ''}:${s.kunten.color ?? ''}:${s.kunten.placement ?? ''}`;
  return key;
}

function singleSpanKey(s: InlineSpan): string {
  let key = s.text + (s.bold ? (s.italic ? '|true|true|' : '|true|false|') : (s.italic ? '|false|true|' : '|false|false|'));
  if (s.ref !== undefined) {
    // Page zero, an absent page and an identifier ending in "@a0"
    // are different targets, including on an already resolved label.
    key += `|ref:${JSON.stringify([s.ref.resourceId, !!s.ref.anchor, s.ref.pageIndex, !!s.ref.breakable])}`;
  }
  if (s.footnote !== undefined) {
    key += `|fn:${s.footnote.id}${s.footnote.scale !== undefined ? `@${s.footnote.scale}` : ''}${s.footnote.place ? `:${s.footnote.place}` : ''}`;
  }
  if (s.chip !== undefined) key += chipCacheKey(s.chip);
  if (s.math !== undefined) key += mathCacheKey(s);
  if (s.swatch !== undefined) {
    key += `|sw:${s.swatch.color}${s.swatch.icon ? `:${JSON.stringify(s.swatch.icon)}` : ''}${s.swatch.box ? `:${JSON.stringify(s.swatch.box)}` : ''}`;
  }
  if (s.script) key += `|${s.script}`;
  if (s.smallCaps) key += '|sc';
  if (s.fixedSpace) key += '|fx';
  if (s.url) key += '|url';
  if (s.codeSpace) key += `|cs:${JSON.stringify(s.codeSpace)}`;
  if (s.labelTab) key += `|lt:${s.labelTab}`;
  if (s.tab) key += `|tab:${s.tab.px ? JSON.stringify(s.tab.px) : ''}`;
  if (s.combineUpright) key += '|tcy';
  if (s.orientation === 'upright') key += '|up';
  else if (s.orientation === 'sideways') key += '|side';
  const ann = annotationCacheKey(s);
  if (ann !== '') key += ann;
  return key;
}

function buildRichCacheKey(
  spans: InlineSpan[],
  normalFont: string,
  boldFont: string,
  italicFont: string,
  boldItalicFont: string,
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
): string {
  let spanKey: string;
  if (spans.length === 1) {
    spanKey = singleSpanKey(spans[0]!);
  } else if (spans.length === 0) {
    spanKey = '';
  } else {
    const parts = new Array<string>(spans.length);
    for (let i = 0; i < spans.length; i++) parts[i] = singleSpanKey(spans[i]!);
    spanKey = parts.join('\x01');
  }
  const flags = scanCjkAndWordList(spanKey);
  const cjk = (flags & 1) !== 0;
  return `R\x00${spanKey}\x00${normalFont}\x00${boldFont}\x00${italicFont}\x00${boldItalicFont}\x00${maxWidthPx}\x00${lineHeightPx}\x00${optionsKey(options)}${cjkKey(cjk, options)}${cjkLinkKey(spans, cjk)}${(flags & 2) !== 0 ? `\x00wl${wordListGeneration()}` : ''}`;
}

/** The ranges of the Markdown links of a text that holds CJK: the CJK
 *  composer gives linked characters segments of their own. Empty for any
 *  other text, so its key is unchanged. */
function cjkLinkKey(spans: InlineSpan[], hasCjk: boolean): string {
  if (!hasCjk) return '';
  let anyLinks = false;
  for (let i = 0; i < spans.length; i++) {
    const l = spans[i]!.links;
    if (l !== undefined && l.length > 0) { anyLinks = true; break; }
  }
  if (!anyLinks) return '';
  return `\x00ln:${spans.map((s) => (s.links ?? []).map((l) => `${l.start}-${l.end}`).join(',')).join(';')}`;
}

/** A cached result must read exactly like a fresh measure: the block's own
 *  fields (`totalHeight`, `lastLineRunt`, whatever it gains) are carried
 *  whole, and the lines — which the pipeline shifts and stamps — are
 *  copied, each with its box and a list of its own of its segments.
 *
 *  The segments themselves are the cache's (#1609): copying every word of
 *  every line was two thirds of a hit. Whoever changes a placed segment
 *  puts a copy in the line's list instead (a colour in
 *  `marks/characterStyles.ts`, `marks/highlightMarks.ts` and
 *  `pipeline/sections/partPalette/recolor.ts`); the tests run with the
 *  cached segments frozen ({@link freezeMeasured}), so a write to one
 *  throws there. */
function cloneMeasuredBlock(block: MeasuredBlock): MeasuredBlock {
  const src = block.lines;
  const n = src.length;
  const lines = new Array<MeasuredBlock['lines'][number]>(n);
  for (let i = 0; i < n; i++) {
    const l = src[i]!;
    const b = l.bbox;
    lines[i] = {
      ...l,
      bbox: { x: b.x, y: b.y, width: b.width, height: b.height },
      segments: l.segments ? l.segments.slice() : undefined,
    };
  }
  return { ...block, lines };
}

/** Freeze the segments of a block about to be kept, when the host asks
 *  for it (`globalThis.__postextFreezeMeasured`, set by the test setup,
 *  `src/__tests__/freezeMeasured.ts`): the copies handed out share them. */
function freezeMeasured(block: MeasuredBlock): void {
  if ((globalThis as { __postextFreezeMeasured?: boolean }).__postextFreezeMeasured !== true) return;
  for (const line of block.lines) for (const seg of line.segments ?? []) Object.freeze(seg);
}

/** Whether a cache key sets text in one of `families` (lower case): the
 *  key holds the font strings it was measured with. A key whose text
 *  names the family counts too, which only costs a measure. */
function keyNamesFamily(key: string, families: ReadonlySet<string>): boolean {
  const lower = key.toLowerCase();
  for (const f of families) if (lower.includes(f)) return true;
  return false;
}

/** `cache`, its blocks measured in faces that changed since it was filled
 *  dropped (#629): a host that keeps its cache across font loads gets
 *  fresh lines without clearing it. A cache not stamped yet is stamped. */
function current(cache: MeasurementCache): MeasurementCache {
  const generation = measurementGeneration();
  if (cache._generation === generation) return cache;
  if (cache._generation !== undefined && cache._blocks.size > 0) {
    const { all, families } = evictionsSince(cache._generation);
    if (all) cache._blocks.clear();
    else for (const key of cache._blocks.keys()) if (keyNamesFamily(key, families)) cache._blocks.delete(key);
  }
  cache._generation = generation;
  return cache;
}

/** Upper bound on entries retained in a single `MeasurementCache._blocks` map:
 *  large enough to cover every block of any single chapter across all passes
 *  while preventing unbounded multi-chapter or multi-book heap growth (#2342). */
const MAX_CACHE_BLOCKS = 4_000;

/** Formula geometry is part of the key. Its potentially large drawing
 *  belongs to this request, even when only the ink or accessible SVG
 *  changed. Segments are in logical order (including on bidi lines).
 *  Replace only the caller's copies of formula segments. */
function bindDrawings(block: MeasuredBlock, spans: readonly InlineSpan[]): void {
  let index = 0;
  for (const { segments } of block.lines) {
    if (!segments) continue;
    for (let i = 0; i < segments.length; i++) {
      const segment = segments[i]!;
      if (!segment.mathRender) continue;
      while (index < spans.length && !(spans[index]!.math && spans[index]!.mathRender)) index++;
      const mathRender = spans[index++]?.mathRender;
      if (mathRender && segment.mathRender !== mathRender) {
        const updated = { ...segment, mathRender };
        segments[i] = Object.isFrozen(segment) ? Object.freeze(updated) : updated;
      }
    }
  }
}

/** The cached block under `key`, or `measure()` kept under it: a copy
 *  either way. `started` is when the caller began building the key, read
 *  only when a benchmark listens (`util/perfTap.ts`). */
function throughCache(
  cache: MeasurementCache, key: string, started: number, measure: () => MeasuredBlock, spans?: readonly InlineSpan[],
): MeasuredBlock {
  const tap = perfTap();
  const blocks = current(cache)._blocks;
  const cached = blocks.get(key);
  const found = tap ? perfNow() : 0;
  tap?.('measure.key', found - started);
  if (cached) {
    // Refresh recency so repeated refrains/headings across chapters stay hot.
    blocks.delete(key);
    blocks.set(key, cached);
    const copy = cloneMeasuredBlock(cached);
    if (spans?.some(s => s.mathRender)) bindDrawings(copy, spans);
    tap?.('measure.hit', perfNow() - found);
    return copy;
  }
  const result = measure();
  freezeMeasured(result);
  if (blocks.size >= MAX_CACHE_BLOCKS) {
    let drop = MAX_CACHE_BLOCKS >> 2;
    for (const oldKey of blocks.keys()) {
      blocks.delete(oldKey);
      if (--drop <= 0) break;
    }
  }
  blocks.set(key, result);
  tap?.('measure.miss', perfNow() - found);
  return cloneMeasuredBlock(result);
}

export function cachedMeasureBlock(
  text: string,
  font: string,
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
  cache: MeasurementCache,
): MeasuredBlock {
  const started = perfTap() ? perfNow() : 0;
  const key = buildPlainCacheKey(text, font, maxWidthPx, lineHeightPx, options);
  return throughCache(cache, key, started, () => measureBlock(text, font, maxWidthPx, lineHeightPx, options));
}

/** {@link cachedMeasureRichBlock} for a table cell's paragraph or a piece
 *  of a caption or a note ({@link measureRichSnippet}), in a key space of
 *  its own: a text of nothing but no-break spaces sets a line there and
 *  none in the body (#781). */
export function cachedMeasureRichSnippet(
  spans: InlineSpan[],
  normalFont: string,
  boldFont: string,
  italicFont: string,
  boldItalicFont: string,
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
  cache: MeasurementCache,
): MeasuredBlock {
  const started = perfTap() ? perfNow() : 0;
  const key = `S${buildRichCacheKey(spans, normalFont, boldFont, italicFont, boldItalicFont, maxWidthPx, lineHeightPx, options)}`;
  return throughCache(cache, key, started, () => measureRichSnippet(spans, normalFont, boldFont, italicFont, boldItalicFont, maxWidthPx, lineHeightPx, options), spans);
}

export function cachedMeasureRichBlock(
  spans: InlineSpan[],
  normalFont: string,
  boldFont: string,
  italicFont: string,
  boldItalicFont: string,
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
  cache: MeasurementCache,
): MeasuredBlock {
  const started = perfTap() ? perfNow() : 0;
  const key = buildRichCacheKey(spans, normalFont, boldFont, italicFont, boldItalicFont, maxWidthPx, lineHeightPx, options);
  return throughCache(cache, key, started, () => measureRichBlock(spans, normalFont, boldFont, italicFont, boldItalicFont, maxWidthPx, lineHeightPx, options), spans);
}
