import type { ColorValue, Dimension } from '../page.js';
import type { ResourceCounterFormat, ResourceCounterReset } from '../resources/resourceTypes.js';

/** Mathematics: whether it renders, its size and colour, and the spacing and
 *  numbering of equations. */
export interface MathConfig {
  /** Enable LaTeX rendering. When false, `$...$` / `$$...$$` spans are
   *  still parsed (so warnings track unclosed delimiters) but rendered as
   *  their literal TeX source. */
  enabled?: boolean;
  /** Scale applied to the surrounding text's font size when rendering math:
   *  one em of the formula's TeX font is that size × this factor — the body
   *  size for display formulas and for inline maths in body text, the
   *  enclosing block's size for inline maths in a heading, a paragraph
   *  style, a caption or a callout body. 1.0 = match the surrounding text
   *  (since postext 1.5; up to 1.4 formulas came out about 13% larger, and
   *  1.131 reproduces that size. The display margins in `em` follow the
   *  formula's size, so 1.4's pages also need them divided by 1.131:
   *  `pinLegacyMathSize` in `postext/bundle` does both, and configurations
   *  stored by 1.4 are read through it). Range: typically 0.5–2.0. */
  fontSizeScale?: number;
  /** Formula colour. If omitted, inherits the body colour. */
  color?: ColorValue;
  /** Top margin for display math blocks. */
  marginTop?: Dimension;
  /** Bottom margin for display math blocks. Baseline grid snap uses this
   *  as the *minimum* bottom gap (the grid always wins). */
  marginBottom?: Dimension;
  /** Indent the first line of a paragraph that follows a display formula,
   *  as any other paragraph. Default `true`. `false` sets every paragraph
   *  right after a display formula flush, as the continuation of the
   *  sentence the formula interrupted ("where …"). A formula written inside
   *  a paragraph — no blank line above it nor below it — is always followed
   *  flush: the text under its closing `$$` continues that paragraph,
   *  whatever this says. */
  indentAfterDisplay?: boolean;
  /** Keep a display formula in the column of the line that leads into it
   *  (TeX's predisplay penalty): when the formula does not fit under the
   *  last line of the paragraph before it, that line goes to the next
   *  column or page with the formula — the whole paragraph when the lines
   *  left behind would break the widow rule (fewer than `widowMinLines`,
   *  when `avoidWidows` is on). The carried line stands alone at the head
   *  of the next column. Default `false`: the formula alone moves on. */
  keepWithLeadIn?: boolean;
  /** Snap the flow back onto the baseline grid under a display formula,
   *  `marginBottom` rounded up to whole grid lines. `false` keeps its exact
   *  margin: the text after it may sit off the grid until the next block
   *  that snaps. Default `true`. */
  snapToGrid?: boolean;
  /** Open a display formula on a grid line: the space above it rounds up
   *  so its top sits on the baseline grid, `marginTop` a minimum — the rule
   *  lists have in `snapTopToGrid`. Default `false`. */
  snapTopToGrid?: boolean;
  /** Number the display formulas that carry a `\label` (#530). */
  equationNumbering?: EquationNumberingConfig;
  /** The book's TeX macros (#1959), as a preamble's `\newcommand`s:
   *  `{ R: '\\mathbb{R}', norm: '\\left\\lVert #1\\right\\rVert' }`,
   *  `#1`…`#9` the arguments. Expanded before every formula is read, in
   *  every output. */
  macros?: Record<string, string>;
  /** How formulas are written in the HTML and EPUB outputs (#1959):
   *  `'mathml+svg'` (default) the drawing for sight and MathML for screen
   *  readers and braille; `'mathml'` MathML alone, drawn by the reading
   *  system; `'svg'` the drawing with its alt text only. */
  output?: { html?: MathOutputMode; epub?: MathOutputMode };
  /** The text a formula's drawing is named by (the PDF's `Formula` /Alt,
   *  the drawing's label): `'tex'` (default) its TeX, `'speech'` the
   *  formula read aloud in the book's language, `'none'` nothing. */
  altText?: 'speech' | 'tex' | 'none';
  /** How `altText: 'speech'` reads formulas. */
  speech?: MathSpeechConfig;
}

/** Where MathML goes in an output (#1959). */
export type MathOutputMode = 'mathml+svg' | 'mathml' | 'svg';

/** Spoken alt text (#1959). */
export interface MathSpeechConfig {
  /** `'clearspeak'` (default; plain words, English only, MathSpeak in
   *  other languages) or `'mathspeak'`. */
  style?: 'clearspeak' | 'mathspeak';
  /** The language to speak, when not the book's `locale`. */
  locale?: string;
}

/** How labelled display formulas are numbered (#530): a `\label{eq:x}`
 *  in a display formula (on a row of an `align` or `gather`) numbers it in
 *  reading order, unless the row says `\nonumber` or `\notag`. An
 *  explicit `\tag{…}` prints as written and is not counted. */
export interface EquationNumberingConfig {
  /** Default `true`. `false` prints no number (a `\label` is dropped)
   *  and a reference prints the equation's page. */
  enabled?: boolean;
  /** Template of the number: `{n}` (the counter) and `{h1}`..`{h6}`
   *  (heading numbers), as a resource type's, with the same style suffix
   *  (`'{h1:A}.{n}'`, #730). Default `'{n}'`; `'{h1}.{n}'` numbers by
   *  chapter (with `resetOn: 'h1'`). */
  numberingTemplate?: string;
  /** When the counter starts again at 1. Default `'never'`. */
  resetOn?: ResourceCounterReset;
  /** How `{n}` is written. Default `'decimal'`. */
  counterFormat?: ResourceCounterFormat;
  /** The number as the formula and `\eqref` print it, `{n}` standing for
   *  the number: `'({n})'` (default), `'[{n}]'`, `'{n}'`. `\ref` prints
   *  the bare number. */
  format?: string;
}

/** {@link EquationNumberingConfig} with every value resolved. */
export interface ResolvedEquationNumberingConfig {
  enabled: boolean;
  numberingTemplate: string;
  resetOn: ResourceCounterReset;
  counterFormat: ResourceCounterFormat;
  format: string;
}

/** `MathConfig` with every default filled in. */
export interface ResolvedMathConfig {
  enabled: boolean;
  fontSizeScale: number;
  color?: ColorValue;
  marginTop: Dimension;
  marginBottom: Dimension;
  indentAfterDisplay: boolean;
  keepWithLeadIn: boolean;
  snapToGrid: boolean;
  snapTopToGrid: boolean;
  equationNumbering: ResolvedEquationNumberingConfig;
  macros: Record<string, string>;
  output: { html: MathOutputMode; epub: MathOutputMode };
  altText: 'speech' | 'tex' | 'none';
  speech: { style: 'clearspeak' | 'mathspeak'; locale?: string };
}
