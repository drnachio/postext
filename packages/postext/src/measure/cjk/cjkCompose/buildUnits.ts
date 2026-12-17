// The units of a paragraph built from its spans, notes included
// (#1276: split out of cjkCompose.ts).
import type { InlineSpan, InlineWarichu } from '../../../parse/index.js';
import { getMeasureLanguage, setMeasureLanguage, measureTextWidth, widthMapFor } from '../../canvas.js';
import { spanShapingLanguage } from '../../spanLanguage.js';
import { setsObject, refLabelTokens, atomicSpanToken, textWidth, URL_LIKE_RE, stackedScriptPairs, scriptMetrics, pickSpanFont } from '../../rich.js';
import { cjkClassOf, isCjkGrapheme } from '../cjkClasses.js';
import { graphemesOf, graphemeCount, isSimpleGraphemes } from '../../graphemes.js';
import { isBreakingSpace, isBreakingSpaceCode } from '../../spaces.js';
import { fontEm, cellAdvance, verticalTrackCount, getMeasureRegion } from '../../vertical.js';
import { isVerticalCell } from '../../../writing/writingMode.js';
import { withFontSize } from '../cjkAnnotate.js';
import { type MarkRouting, emOfFont, combineMarkPairs, routeSharedMarks, isSharedMarkCode } from './prepareUnits.js';
import { rubyBaseUnit, attachKunten } from './ruby.js';
import { type Fonts, type Unit, type UnitStyle, orientedUnits, styleOf, numberCellEdges, isCjkHere, pairable } from './units.js';

/** The units of a paragraph's spans, the characters of each warichu note
 *  (#195) measured at the note's size and flagged with it, between the
 *  note's brackets (added text at the body size, in the note's colour). */
export function buildAllUnits(spans: readonly InlineSpan[], fonts: Fonts, letterSpacingPx: number, vertical: boolean, route: MarkRouting): Unit[] {
  if (!spans.some((s) => s.warichu)) return buildUnits(spans, fonts, letterSpacingPx, vertical, route);
  const out: Unit[] = [];
  let i = 0;
  while (i < spans.length) {
    const note = spans[i]!.warichu;
    let j = i + 1;
    while (j < spans.length && spans[j]!.warichu === note) j++;
    const group = spans.slice(i, j);
    if (!note) out.push(...buildUnits(group, fonts, letterSpacingPx, vertical, route));
    else out.push(...noteUnits(group, note, fonts, vertical));
    i = j;
  }
  return out;
}

/** The units of one warichu note: its characters at the note's size (a
 *  word space inside it is a character of the note), its brackets. */
function noteUnits(spans: readonly InlineSpan[], note: InlineWarichu, fonts: Fonts, vertical: boolean): Unit[] {
  const size = note.fontString ? fontEm(note.fontString) : emOfFont(fonts.normal) / 2;
  const noteFonts: Fonts = {
    normal: withFontSize(fonts.normal, size),
    bold: withFontSize(fonts.bold, size),
    italic: withFontSize(fonts.italic, size),
    boldItalic: withFontSize(fonts.boldItalic, size),
  };
  const inner = buildUnits(spans, noteFonts, 0, vertical, false);
  for (const u of inner) {
    u.note = note;
    if (u.kind === 'space') {
      u.kind = 'text';
      u.firstCjk = u.lastCjk = false;
      u.noteSpace = true;
    }
  }
  const bracket = (text: string): Unit => {
    const g = graphemesOf(text);
    const cls = cjkClassOf(g[0] ?? '');
    const style: UnitStyle = {
      key: `ins|${note.color ?? ''}|${fonts.normal}`,
      bold: false,
      italic: false,
      font: fonts.normal,
      inserted: true,
      ...(note.color ? { color: note.color } : {}),
    };
    let width = 0;
    for (const c of g) width += cellAdvance(c, fonts.normal, vertical, cjkClassOf(c));
    return {
      kind: 'text',
      text,
      width,
      graphemes: g.length,
      first: cls,
      last: cjkClassOf(g[g.length - 1] ?? ''),
      firstCjk: isCjkGrapheme(g[0] ?? ''),
      lastCjk: isCjkGrapheme(g[g.length - 1] ?? ''),
      style,
      at: 0,
    };
  };
  return [...(note.open ? [bracket(note.open)] : []), ...inner, ...(note.close ? [bracket(note.close)] : [])];
}

/**
 * The units of a paragraph's spans, in order. `letterSpacingPx` (the
 * block's tracking) is measured into every width, per grapheme. In
 * `vertical` text a CJK character advances by its cell (`cellAdvance`).
 */
export function buildUnits(spans: readonly InlineSpan[], fonts: Fonts, letterSpacingPx: number, vertical = false, route: MarkRouting = false): Unit[] {
  const units: Unit[] = [];
  const track1 = letterSpacingPx;
  const vertRegion = vertical ? getMeasureRegion() : 'mainland';
  let zwsp = false;
  // A word joiner (U+2060) before the next unit: no break there, in one
  // span or across two (`**①**⁠文`). It takes no room and is left out.
  let wj = false;
  let hasKunten = false;
  let hasAnyScript = false;
  for (let i = 0; i < spans.length; i++) {
    const s = spans[i]!;
    if (s.kunten) hasKunten = true;
    if (s.script) hasAnyScript = true;
  }
  // Which units open a span and hold all of it (the candidates for stacked
  // scripts), by index.
  const wholeSpan = hasAnyScript ? new Set<number>() : undefined;
  // Where each span's units start, for the kanbun marks (#430).
  const spanStarts: number[] | undefined = hasKunten ? [] : undefined;
  let hasSharedMark = false;

  for (let si = 0; si < spans.length; si++) {
    // A run that names its language is measured in it (#764).
    const span = spans[si]!;
    const ownLanguage = spanShapingLanguage(span);
    const languageBefore = ownLanguage !== undefined ? getMeasureLanguage() : undefined;
    if (ownLanguage !== undefined) setMeasureLanguage(ownLanguage);
    try {
    if (spanStarts !== undefined) spanStarts.push(units.length);
    // A ruby base: one unit, sized with its reading once its neighbours
    // are known (`sizeRubies`).
    if (span.ruby && span.text.length > 0) {
      const u = rubyBaseUnit(span, fonts, letterSpacingPx, vertical);
      if (zwsp) { u.zwspBefore = true; zwsp = false; }
      if (wj) { u.glueBefore = true; wj = false; }
      units.push(u);
      continue;
    }
    if (vertical && (span.combineUpright || span.orientation) && span.text.length > 0 && !setsObject(span)) {
      const first = units.length;
      orientedUnits(span, styleOf(span, fonts, vertical), letterSpacingPx, zwsp, units);
      if (units.length > first && wj) units[first]!.glueBefore = true;
      wj = false;
      zwsp = false;
      hasSharedMark = true;
      continue;
    }
    // A reference whose label is words (#702): one unit per word and per
    // space, each carrying the reference; only the first is glued to the
    // text before it, so a line may break after a space of the label.
    const whole = refLabelTokens(span, fonts.normal, fonts.bold, fonts.italic, fonts.boldItalic, letterSpacingPx)
      ?? atomicSpanToken(span, fonts.normal, fonts.bold, fonts.italic, fonts.boldItalic, letterSpacingPx);
    if (whole !== undefined) {
      const atomics = Array.isArray(whole) ? whole : [whole];
      for (let k = 0; k < atomics.length; k++) {
        const atomic = atomics[k]!;
        const style = styleOf(span, fonts, vertical);
        if (atomic.kind === 'space') {
          units.push({
            kind: 'space',
            text: atomic.text,
            width: atomic.width,
            graphemes: graphemeCount(atomic.text),
            first: 'western',
            last: 'western',
            firstCjk: false,
            lastCjk: false,
            style,
            at: 0,
            token: atomic,
          });
          continue;
        }
        const graphemes = graphemesOf(atomic.text);
        const object = atomic.chip !== undefined || atomic.mathRender !== undefined || atomic.swatch !== undefined;
        const firstG = graphemes[0] ?? '';
        const lastG = graphemes[graphemes.length - 1] ?? '';
        const u: Unit = {
          kind: 'atomic',
          text: atomic.text,
          width: atomic.width,
          graphemes: graphemes.length,
          first: object ? 'ideograph' : cjkClassOf(firstG),
          last: object ? 'ideograph' : cjkClassOf(lastG),
          firstCjk: object || isCjkGrapheme(firstG),
          lastCjk: object || isCjkGrapheme(lastG),
          style,
          at: 0,
          token: atomic,
        };
        if (zwsp) { u.zwspBefore = true; zwsp = false; }
        if (wj || ((atomic.refResourceId !== undefined || atomic.footnoteId !== undefined) && k === 0)) u.glueBefore = true;
        wj = false;
        units.push(u);
      }
      if (atomics.length > 0) continue;
    }
    const text = span.text;
    const textLen = text.length;
    if (textLen === 0) continue;
    const style = styleOf(span, fonts, vertical);
    const hasScriptStyle = style.script !== undefined;
    const font = style.font;
    const vertEm = vertical ? fontEm(font) : 0;
    let widthMap = !vertical && !style.smallCaps ? widthMapFor(font) : undefined;
    const spanFirst = units.length;
    let run: string[] = [];
    let runAt = 0;
    let runLink: string | undefined;
    let space = '';
    let spaceAt = 0;
    // A lone mark that may pair with the next one (—, …), by unit index.
    let pairOpen = -1;
    // The link a character at `offset` of the span is part of: its span and
    // range, so two links to one target stay apart.
    const links = span.links && span.links.length > 0 ? span.links : undefined;
    const linkAt = (offset: number): string | undefined => {
      if (!links) return undefined;
      for (let li = 0; li < links.length; li++) {
        const l = links[li]!;
        if (offset >= l.start && offset < l.end) return `${si}:${li}`;
      }
      return undefined;
    };
    const flushRun = (): void => {
      if (run.length === 0) return;
      const runText = run.join('');
      const firstG = run[0]!;
      const lastG = run[run.length - 1]!;
      // Vertical text: a short number at either end stands in one upright
      // cell (`cjk.uprightDigits`), and the run is Chinese on that side;
      // tracking follows the cell once.
      const cells = vertical ? numberCellEdges(run) : undefined;
      const trackW = letterSpacingPx === 0 ? 0 : letterSpacingPx * (vertical ? verticalTrackCount(runText) : run.length);
      const u: Unit = {
        kind: 'text',
        text: runText,
        width: textWidth(runText, font, style.smallCaps) + trackW,
        graphemes: run.length,
        first: cells?.start ? 'ideograph' : cjkClassOf(firstG),
        last: cells?.end ? 'ideograph' : cjkClassOf(lastG),
        firstCjk: cells?.start === true,
        lastCjk: cells?.end === true,
        style,
        at: runAt,
        run: true,
      };
      if (cells?.start) u.cellStart = true;
      if (cells?.end) u.cellEnd = true;
      if (URL_LIKE_RE.test(runText)) u.url = true;
      if (runLink !== undefined) u.link = runLink;
      if (zwsp) { u.zwspBefore = true; zwsp = false; }
      if (wj || (hasScriptStyle && units.length === spanFirst)) u.glueBefore = true;
      wj = false;
      units.push(u);
      run = [];
      pairOpen = -1;
    };
    const flushSpace = (): void => {
      if (space === '') return;
      const gc = graphemeCount(space);
      units.push({
        kind: 'space',
        text: space,
        width: measureTextWidth(space, font) + (letterSpacingPx === 0 ? 0 : letterSpacingPx * gc),
        graphemes: gc,
        first: 'western',
        last: 'western',
        firstCjk: false,
        lastCjk: false,
        style,
        at: spaceAt,
      });
      space = '';
      pairOpen = -1;
    };
    const charAdvance = (g: string, cls: Unit['first']): number => {
      if (vertical) {
        if (isVerticalCell(g)) return vertRegion === 'mainland' && cls === 'interpunct' ? vertEm * 0.5 : vertEm;
        return measureTextWidth(g, font);
      }
      if (widthMap !== undefined) {
        const cached = widthMap.get(g);
        if (cached !== undefined) return cached;
        const measured = measureTextWidth(g, font);
        widthMap = widthMapFor(font);
        return measured;
      }
      return style.smallCaps ? textWidth(g, font, true) : cellAdvance(g, font, false, cls);
    };
    const pushCjkWidth = (g: string, cls: Unit['first'], width: number, gAt: number, link: string | undefined): void => {
      const u: Unit = {
        kind: 'text',
        text: g,
        width,
        graphemes: 1,
        first: cls,
        last: cls,
        firstCjk: true,
        lastCjk: true,
        style,
        at: gAt,
      };
      if (link !== undefined) u.link = link;
      if (zwsp) { u.zwspBefore = true; zwsp = false; }
      if (wj || (hasScriptStyle && units.length === spanFirst)) u.glueBefore = true;
      wj = false;
      units.push(u);
    };
    const pushCjk = (g: string, cls: Unit['first'], gAt: number, link: string | undefined): void => {
      pushCjkWidth(g, cls, charAdvance(g, cls) + track1, gAt, link);
    };

    if (isSimpleGraphemes(text)) {
      const vertHanWidth = vertEm + track1;
      for (let i = 0; i < textLen; i++) {
        const c = text.charCodeAt(i);
        if ((c >= 0x4E00 && c <= 0x9FFF) || (c >= 0x3400 && c <= 0x4DBF)) {
          if (space !== '') flushSpace();
          if (run.length > 0) flushRun();
          const g = text[i]!;
          const link = links !== undefined ? linkAt(i) : undefined;
          if (vertical) pushCjkWidth(g, 'ideograph', vertHanWidth, i, link);
          else pushCjk(g, 'ideograph', i, link);
          pairOpen = -1;
          continue;
        }
        if (isBreakingSpaceCode(c)) {
          if (run.length > 0) flushRun();
          wj = false;
          if (space === '') spaceAt = i;
          space += text[i]!;
          continue;
        }
        if (space !== '') flushSpace();
        if (c === 0x200B) {
          if (run.length > 0) flushRun();
          zwsp = true;
          pairOpen = -1;
          continue;
        }
        if (c === 0x2060) {
          if (run.length > 0) flushRun();
          wj = true;
          pairOpen = -1;
          continue;
        }
        if (c === 0x00AD) continue;
        const g = text[i]!;
        const link = links !== undefined ? linkAt(i) : undefined;
        if (!isCjkHere(g, i > 0 ? text[i - 1] : undefined, i + 1 < textLen ? text[i + 1] : undefined)) {
          if (run.length > 0 && link !== runLink) flushRun();
          if (run.length === 0) {
            runAt = i;
            runLink = link;
          }
          run.push(g);
          continue;
        }
        if (run.length > 0) flushRun();
        if (isSharedMarkCode(c)) hasSharedMark = true;
        if (pairOpen >= 0 && units[pairOpen]!.text === g && !zwsp && units[pairOpen]!.link === link) {
          const u = units[pairOpen]!;
          u.text += g;
          u.width += charAdvance(g, u.first) + track1;
          u.graphemes = 2;
          u.first = u.last = c === 0x2026 || c === 0x22EF ? 'ellipsis' : 'dash';
          pairOpen = -1;
          continue;
        }
        let cls = cjkClassOf(g);
        if (c === 0x2014 || c === 0x2015) cls = 'connector';
        pushCjk(g, cls, i, link);
        pairOpen = pairable(g) ? units.length - 1 : -1;
      }
    } else {
      const graphemes = graphemesOf(text);
      let at = 0;
      for (let i = 0; i < graphemes.length; i++) {
        const g = graphemes[i]!;
        const gAt = at;
        at += g.length;
        if (isBreakingSpace(g[0])) {
          if (run.length > 0) flushRun();
          wj = false;
          if (space === '') spaceAt = gAt;
          space += g;
          continue;
        }
        if (space !== '') flushSpace();
        if (g === '\u200B') {
          if (run.length > 0) flushRun();
          zwsp = true;
          pairOpen = -1;
          continue;
        }
        if (g === '\u2060') {
          if (run.length > 0) flushRun();
          wj = true;
          pairOpen = -1;
          continue;
        }
        if (g === '\u00AD') continue;
        const link = links !== undefined ? linkAt(gAt) : undefined;
        if (!isCjkHere(g, graphemes[i - 1], graphemes[i + 1])) {
          if (run.length > 0 && link !== runLink) flushRun();
          if (run.length === 0) {
            runAt = gAt;
            runLink = link;
          }
          run.push(g);
          continue;
        }
        if (run.length > 0) flushRun();
        if (g.length === 1 && isSharedMarkCode(g.charCodeAt(0))) hasSharedMark = true;
        if (pairOpen >= 0 && units[pairOpen]!.text === g && !zwsp && units[pairOpen]!.link === link) {
          const u = units[pairOpen]!;
          u.text += g;
          u.width += cellAdvance(g, font, vertical, u.first) + track1;
          u.graphemes = 2;
          u.first = u.last = g === '\u2026' || g === '\u22EF' ? 'ellipsis' : 'dash';
          pairOpen = -1;
          continue;
        }
        let cls = cjkClassOf(g);
        if (g === '\u2014' || g === '\u2015') cls = 'connector';
        pushCjk(g, cls, gAt, link);
        pairOpen = pairable(g) ? units.length - 1 : -1;
      }
    }
    if (run.length > 0) flushRun();
    if (space !== '') flushSpace();
    if (wholeSpan !== undefined && units.length === spanFirst + 1 && units[spanFirst]!.kind === 'text') wholeSpan.add(spanFirst);
    } finally {
      if (ownLanguage !== undefined) setMeasureLanguage(languageBefore);
    }
  }

  if (hasKunten) attachKunten(spans, spanStarts!, units);

  // A subscript and a superscript that touch are set one over the other
  // (EF-80): the first advances nothing, the second the pair's advance, and
  // the two never part.
  if (wholeSpan !== undefined && units.some((u) => u.style.script)) {
    const scripts = units.map((u, i) => (wholeSpan.has(i) && u.style.script && !u.style.smallCaps ? u.style.script : undefined));
    for (const i of stackedScriptPairs(scripts)) {
      const a = units[i]!;
      const b = units[i + 1]!;
      const sub = a.style.script === 'sub' ? a : b;
      sub.style = {
        ...sub.style,
        key: `${sub.style.key}|stacked`,
        baselineShift: scriptMetrics(pickSpanFont(sub.style.bold, sub.style.italic, fonts.normal, fonts.bold, fonts.italic, fonts.boldItalic), 'sub', true).baselineShift,
      };
      b.width = Math.max(a.width, b.width);
      a.width = 0;
      a.stacked = 'first';
      b.stacked = 'second';
      b.glueBefore = true;
    }
  }
  if (vertical && getMeasureRegion() === 'japan') combineMarkPairs(units, letterSpacingPx);
  if (route && hasSharedMark) routeSharedMarks(units, letterSpacingPx, vertical, route === 'dashes');
  return units;
}
