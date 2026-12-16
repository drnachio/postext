// The options a block's text is measured with: indents (a drop cap's
// lines among them), breaking, runts, tracking and hyphenation
// (#1278: split out of measureContentBlock.ts).
import { lineIndentAt, type MeasureBlockOptions } from '../../../measure/types.js';
import { memoizeMeasureOptions } from '../../../measure/cache.js';
import { computeMeasureViewport } from '../buildHelpers.js';
import { justifyTrackingPx } from './helpers.js';
import { kashidaMeasureOptions } from '../../../measure/rtl/kashida.js';
import type { MeasureContentBlockOptions } from './types.js';
import type { ResolvedConfig } from '../../../vdt/document.js';
import type { BlockKind } from '../buildBlockKind.js';
import type { BlockStyle } from '../../styles.js';
import type { VDTBlockType } from '../../../vdt/blocks.js';
import type { ListBulletStyle } from '../../text/lists.js';
import type { ContentBlock } from '../../../parse/index.js';
import type { TabSettings } from '../../../measure/tabs.js';
import { fullPlainOffsetBack, type PreparedDropCap } from '../../text/dropCap.js';
import { stackBreaking } from '../../text/stacks.js';
import { spaceBreaking } from '../../text/spaceBreaks.js';
import { hyphenBreaking } from '../../text/hyphenRules.js';

/** What createMeasureOptions takes from the pass. */
export interface MeasureOptionsDeps {
  opts: MeasureContentBlockOptions | undefined;
  resolved: ResolvedConfig;
  kind: BlockKind;
  style: BlockStyle;
  vdtType: VDTBlockType;
  listBullet: ListBulletStyle | undefined;
  contentBlock: ContentBlock;
  prepared: { block: ContentBlock; tabs?: TabSettings; };
  dropCap: PreparedDropCap | undefined;
  measureFirstLineIndent: number;
  measureHangingIndent: boolean;
  measureLineIndents: number[] | undefined;
  effectiveFirstLineIndent: number;
  runtActive: boolean;
  letterSpacingPx: number;
}

interface BodyBreaking {
  spaceBreaks: ReturnType<typeof spaceBreaking>;
  stacks: ReturnType<typeof stackBreaking>;
  hyphen: ReturnType<typeof hyphenBreaking>;
  optimalRaggedBase: boolean;
}

const bodyBreakingCache = new WeakMap<ResolvedConfig['bodyText'], BodyBreaking>();
const commonOptionsCache = new WeakMap<BlockStyle, WeakMap<ResolvedConfig['bodyText'], Map<string, MeasureBlockOptions>>>();

function bodyBreakingFor(body: ResolvedConfig['bodyText']): BodyBreaking {
  let cached = bodyBreakingCache.get(body);
  if (!cached) {
    const spaceBreaks = spaceBreaking(body);
    const stacks = stackBreaking(body);
    cached = {
      spaceBreaks,
      stacks,
      hyphen: hyphenBreaking(body.hyphenation),
      optimalRaggedBase: body.optimalRagged || spaceBreaks !== undefined || stacks !== undefined,
    };
    bodyBreakingCache.set(body, cached);
  }
  return cached;
}

export function createMeasureOptions(deps: MeasureOptionsDeps): { measureOptions: MeasureBlockOptions } {
  const {
    opts, resolved, kind, style, vdtType, listBullet, contentBlock, prepared, dropCap,
    measureFirstLineIndent, measureHangingIndent, measureLineIndents, effectiveFirstLineIndent,
    runtActive, letterSpacingPx
  } = deps;
  const body = resolved.bodyText;
  const wordSpacingPx = style.wordSpacingPx ?? 0;
  const maxStretchRatio = style.maxWordSpacing ?? body.maxWordSpacing;
  const minShrinkRatio = style.minWordSpacing ?? body.minWordSpacing;
  const hasLabelTab = measureHangingIndent && !measureLineIndents && !dropCap && contentBlock.spans.some((s) => s.labelTab);
  const canCache = dropCap === undefined
    && measureLineIndents === undefined
    && !hasLabelTab
    && !kind.numberLabelLength
    && prepared.tabs === undefined
    && opts?.avoidHyphenAtLines === undefined
    && opts?.keepBreaks === undefined
    && opts?.breakAt === undefined
    && !(contentBlock.givenBreaks && contentBlock.givenBreaks.length > 0)
    && !(opts?.restColumnWidths && opts.restColumnWidths.length > 0)
    && !(opts?.lineInsets && opts.lineInsets.length > 0)
    && opts?.looseness === undefined
    && opts?.gridTrackingEm === undefined;

  if (canCache) {
    let byBody = commonOptionsCache.get(style);
    if (!byBody) commonOptionsCache.set(style, (byBody = new WeakMap()));
    let byKey = byBody.get(body);
    if (!byKey) byBody.set(body, (byKey = new Map()));
    const key = `${vdtType}|${contentBlock.direction ?? ''}|${effectiveFirstLineIndent}|${measureHangingIndent ? 1 : 0}|${runtActive ? 1 : 0}|${letterSpacingPx}|${wordSpacingPx}|${minShrinkRatio}|${maxStretchRatio}`;
    const hit = byKey.get(key);
    if (hit !== undefined) return { measureOptions: hit };
    const br = bodyBreakingFor(body);
    const opt: MeasureBlockOptions = {
      textAlign: style.textAlign,
      hyphenate: style.hyphenate,
      firstLineIndentPx: effectiveFirstLineIndent,
      hangingIndent: measureHangingIndent,
      optimal: body.optimalLineBreaking,
      maxStretchRatio,
      minShrinkRatio,
      runtPenalty: runtActive ? body.runtPenalty : 0,
      runtMinCharacters: runtActive ? body.runtMinCharacters : 0,
      runtGraded: runtActive && body.gradedRuntPenalty ? true : undefined,
      stacks: br.stacks,
      spaceBreaks: br.spaceBreaks,
      ...br.hyphen,
      avoidHyphenAtLines: undefined,
      looseness: undefined,
      letterSpacingPx: letterSpacingPx !== 0 ? letterSpacingPx : undefined,
      wordSpacingPx: wordSpacingPx !== 0 ? wordSpacingPx : undefined,
      hyphenationZonePx: style.hyphenationZonePx,
      justifyTrackingPx: justifyTrackingPx(resolved, style, vdtType, contentBlock.text, undefined),
      kashida: style.textAlign === 'justify' && vdtType !== 'heading'
        ? kashidaMeasureOptions(body, style.fontString, style.fontSizePx)
        : undefined,
      breakAfterDashes: body.breakAfterDashes ? true : undefined,
      justifyForcedBreaks: body.justifyHardBreaks && style.textAlign === 'justify' ? true : undefined,
      breakAfterHyphens: body.breakAfterHyphens ? true : undefined,
      hyphenateCompounds: body.hyphenation.compounds ? undefined : false,
      repeatHyphen: body.repeatHyphen ? true : undefined,
      optimalRagged: br.optimalRaggedBase && style.textAlign !== 'justify'
        && (vdtType === 'paragraph' || vdtType === 'blockquote' || vdtType === 'listItem')
        ? true
        : undefined,
    };
    if (contentBlock.direction !== undefined) opt.direction = contentBlock.direction;
    if (style.cjkWordBreak !== undefined) opt.cjkWordBreak = style.cjkWordBreak;
    memoizeMeasureOptions(opt);
    byKey.set(key, opt);
    return { measureOptions: opt };
  }

  // The drop cap's lines (#623): its width and gap on each line it sinks,
  // the paragraph's own indents after them (its first-line indent dropped).
  const capIndents = dropCap
    ? (() => {
      const base = { firstLineIndentPx: effectiveFirstLineIndent, hangingIndent: measureHangingIndent, ...(measureLineIndents ? { lineIndentsPx: measureLineIndents } : {}) };
      const after = dropCap.sink === 0 ? 0 : lineIndentAt(base, dropCap.sink);
      return [...dropCap.indents, measureHangingIndent || measureLineIndents ? after : 0];
    })()
    : undefined;
  const br = bodyBreakingFor(body);
  const measureOptions: MeasureBlockOptions = {
    ...(contentBlock.direction !== undefined ? { direction: contentBlock.direction } : {}),
    textAlign: style.textAlign,
    hyphenate: style.hyphenate,
    ...(style.cjkWordBreak !== undefined ? { cjkWordBreak: style.cjkWordBreak } : {}),
    firstLineIndentPx: capIndents ? 0 : effectiveFirstLineIndent,
    hangingIndent: capIndents ? false : measureHangingIndent,
    ...(capIndents ? { lineIndentsPx: capIndents } : measureLineIndents ? { lineIndentsPx: measureLineIndents } : {}),
    ...(hasLabelTab ? { labelColumnPx: measureFirstLineIndent } : {}),
    ...(kind.numberLabelLength ? { labelLength: kind.numberLabelLength } : {}),
    ...(prepared.tabs ? { tabs: prepared.tabs } : {}),
    optimal: body.optimalLineBreaking,
    maxStretchRatio,
    minShrinkRatio,
    runtPenalty: runtActive ? body.runtPenalty : 0,
    runtMinCharacters: runtActive ? body.runtMinCharacters : 0,
    runtGraded: runtActive && body.gradedRuntPenalty ? true : undefined,
    stacks: br.stacks,
    spaceBreaks: br.spaceBreaks,
    ...br.hyphen,
    avoidHyphenAtLines: opts?.avoidHyphenAtLines,
    ...(opts?.keepBreaks ? { keepBreaks: opts.keepBreaks } : {}),
    // The offset counts in the paragraph's text; its lines are broken
    // without the drop cap's initial.
    ...(opts?.breakAt !== undefined ? { breakAt: dropCap ? fullPlainOffsetBack(dropCap, opts.breakAt) : opts.breakAt } : {}),
    ...(contentBlock.givenBreaks && contentBlock.givenBreaks.length > 0 ? { givenBreaks: contentBlock.givenBreaks } : {}),
    ...(opts?.restColumnWidths && opts.restColumnWidths.length > 0
      ? {
        restWidths: opts.restColumnWidths.map((s) => ({
          fromLine: s.fromLine,
          maxWidthPx: computeMeasureViewport(s.columnWidth, style, listBullet).measureMaxWidth,
        })),
      }
      : {}),
    ...(opts?.lineInsets && opts.lineInsets.length > 0 ? { lineInsets: opts.lineInsets } : {}),
    looseness: opts?.looseness,
    letterSpacingPx: letterSpacingPx !== 0 ? letterSpacingPx : undefined,
    wordSpacingPx: wordSpacingPx !== 0 ? wordSpacingPx : undefined,
    hyphenationZonePx: style.hyphenationZonePx,
    justifyTrackingPx: justifyTrackingPx(resolved, style, vdtType, contentBlock.text, opts?.gridTrackingEm),
    kashida: style.textAlign === 'justify' && vdtType !== 'heading'
      ? kashidaMeasureOptions(body, style.fontString, style.fontSizePx)
      : undefined,
    breakAfterDashes: body.breakAfterDashes ? true : undefined,
    justifyForcedBreaks: body.justifyHardBreaks && style.textAlign === 'justify' ? true : undefined,
    breakAfterHyphens: body.breakAfterHyphens ? true : undefined,
    hyphenateCompounds: body.hyphenation.compounds ? undefined : false,
    repeatHyphen: body.repeatHyphen ? true : undefined,
    optimalRagged: br.optimalRaggedBase && style.textAlign !== 'justify'
      && (vdtType === 'paragraph' || vdtType === 'blockquote' || vdtType === 'listItem')
      ? true
      : undefined,
  };
  return {
    measureOptions
  };
}
