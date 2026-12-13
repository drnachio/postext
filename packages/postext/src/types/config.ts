import type { FrameLookEntry, LabelStyle, PageTemplate } from '../composed/types.js';
import type { ConfigOverride } from '../defaults/configLayers.js';
import type { BodyTextConfig } from './text/bodyText.js';
import type { IndexConfig } from './structure/bookIndex.js';
import type { CalloutStyleConfig } from './boxes/callouts.js';
import type { CitationsConfig, CrossRefsConfig } from './structure/citations.js';
import type { CjkConfig } from './text/cjk.js';
import type { CodeStyleConfig } from './text/code.js';
import type { ComicsConfig, ComposedViewerLeafConfig } from './comics.js';
import type { DebugConfig } from './output/debug.js';
import type { DieCutsConfig } from './dieCuts.js';
import type { DiagramStyleConfig } from './resources/diagramStyles.js';
import type { ExerciseStyleConfig, ExercisesConfig } from './boxes/exercises.js';
import type { FolioConfig } from './output/folio.js';
import type { ProductionConfig } from './output/production.js';
import type { CoverConfig } from './output/cover.js';
import type { EpubGenerationConfig } from './output/epub.js';
import type { BrailleConfig } from './output/braille.js';
import type { CustomFontFamily, FontVariationFamily } from './text/fonts.js';
import type { FootnotesConfig } from './structure/footnotes.js';
import type { LinksConfig } from './structure/links.js';
import type { MarkdownConfig } from './structure/markdown.js';
import type { TypographyConfig } from './text/typography.js';
import type { ConditionsConfig, VariablesConfig } from './structure/conditions.js';
import type { GlossaryConfig } from './structure/glossary.js';
import type { HeaderFooterSlot } from './structure/headerFooter.js';
import type { HeadingsConfig } from './structure/headings.js';
import type { HeadingStyleConfig } from './structure/headingStyles.js';
import type { ChipStyleConfig, MarkStyleConfig, CharacterStyleConfig } from './text/inlineStyles.js';
import type { LayoutConfig } from './layout.js';
import type { OrderedListsConfig, UnorderedListsConfig } from './text/lists.js';
import type { DocumentDirection, LocaleTag, NumeralsSetting } from './text/locale.js';
import type { MathConfig } from './text/math.js';
import type { ColorPaletteEntry, PageConfig } from './page.js';
import type { ParagraphStyleConfig } from './text/paragraphStyles.js';
import type { PartsConfig } from './structure/parts.js';
import type { ChecksConfig, ContrastConfig, PdfGenerationConfig, PrintConfig } from './output/print.js';
import type { NumberingConfig, ResourceType } from './resources/resourceTypes.js';
import type { NamedScoreStyleConfig, ScoreStyleConfig } from './resources/scoreStyles.js';
import type { DiagramsConfig, DiagramThemeConfig } from './resources/diagrams.js';
import type { CaptionStyleConfig, NamedTableStyleConfig, TableStyleConfig } from './resources/tableStyles.js';
import type { TocConfig } from './structure/toc.js';
import type { LineNumbersConfig } from './text/verse.js';
import type { VideoStyleConfig } from './resources/video.js';
import type { CanvasViewerConfig, HtmlViewerConfig } from './output/viewers.js';

/** The whole design of a document. Every field is optional: what is left out
 *  takes its default. */
export interface PostextConfig {
  page?: PageConfig;
  layout?: LayoutConfig;
  bodyText?: BodyTextConfig;
  headings?: HeadingsConfig;
  /** Styling for embedded table resources. */
  tableStyle?: TableStyleConfig;
  /** Named table styles a table resource selects with `table.styleId`;
   *  unset fields inherit {@link tableStyle}. Tables without a (known)
   *  style id keep `tableStyle`. */
  tableStyles?: NamedTableStyleConfig[];
  /** Styling for resource captions (numbered label + description). */
  captionStyle?: CaptionStyleConfig;
  /** Styling for embedded SVG diagrams (single-ink reproduction). */
  diagramStyle?: DiagramStyleConfig;
  /** Music scores (notation fences): staff size, music font, spacing (#1173). */
  scoreStyle?: ScoreStyleConfig;
  /** Named score styles a score picks with `{style="…"}`; unset fields
   *  inherit {@link scoreStyle}. */
  scoreStyles?: NamedScoreStyleConfig[];
  /** Diagrams and charts written as code (```` ```mermaid ```` fences),
   *  drawn by Postext in the book's fonts (#1958): theme, fit, style. */
  diagrams?: DiagramsConfig;
  /** Diagram themes of the book's own, picked by id in `diagrams.theme` or
   *  a fence's `theme` attribute; each extends a built-in one. */
  diagramThemes?: DiagramThemeConfig[];
  /** How video resources are printed (poster overlays: play mark, QR
   *  code) and played (player options). */
  videoStyle?: VideoStyleConfig;
  /** Named paragraph styles for `:::paragraphs{style="…"}` containers. */
  paragraphStyles?: ParagraphStyleConfig[];
  /** Named callout styles for `:::callout{type="…"}` containers. Defaults
   *  to a single neutral `note` style when unset. */
  calloutStyles?: CalloutStyleConfig[];
  /** Named exercise styles for `:::exercise{style="…"}` (#1226). One
   *  plain `exercise` style ships when unset. */
  exerciseStyles?: ExerciseStyleConfig[];
  /** The book's exercise settings: edition, solutions, shuffles, digital
   *  behaviour (#1226). */
  exercises?: ExercisesConfig;
  /** Named chip styles for the inline `:chip[text]{style="…"}`. Defaults
   *  to a single `chip` style when unset. */
  chipStyles?: ChipStyleConfig[];
  /** Named character styles for the inline `:span[words]{style="…"}`: the
   *  face, size, weight, colour, tracking and case of a run of words. A
   *  style may name a highlight style (`mark`) for a band or a line.
   *  None by default. */
  characterStyles?: CharacterStyleConfig[];
  /** Named highlight styles for the inline `:mark[text]{style="…"}`
   *  (#888). Defaults to a single pale yellow `mark` style when unset. */
  markStyles?: MarkStyleConfig[];
  /** Part dividers (`:::part` containers): page breaks, body area,
   *  opener design and body typography. */
  parts?: PartsConfig;
  /** Named heading styles applied with `# Title {style="…"}`: a front
   *  matter chapter, an unnumbered appendix, a preface with its own running
   *  heads and page geometry. */
  headingStyles?: HeadingStyleConfig[];
  /** The table of contents a `:::toc` directive prints. */
  toc?: TocConfig;
  /** The back-of-book index a `:::index` directive prints from the
   *  document's `:index` marks. */
  index?: IndexConfig;
  unorderedLists?: UnorderedListsConfig;
  orderedLists?: OrderedListsConfig;
  math?: MathConfig;
  /** Footnotes (`[^id]` markers and `[^id]: …` definitions). */
  footnotes?: FootnotesConfig;
  /** Cross-references to headings and anchors (`:ref{id="sec-intro"}`,
   *  `@sec:intro`): their words and default style (#266). */
  crossRefs?: CrossRefsConfig;
  /** Whether figures and tables count by chapter or through the document
   *  (#2007): `scope: 'auto'` counts through an article's (front matter
   *  with `article`), by chapter in a book. */
  numbering?: NumberingConfig;
  /** Citations (`[@key]`) and the bibliography: style, language and
   *  presentation (#270). */
  citations?: CitationsConfig;
  /** External links in print: the address of each link printed as a note
   *  (its URL, a QR code, or both) or in parentheses (#1302). */
  links?: LinksConfig;
  /** How the Markdown is read (#1950): GitHub-flavoured Markdown (pipe
   *  tables, images, thematic breaks, reference links and autolinks)
   *  turned into resources, section breaks and links, or Postext's own
   *  Markdown alone. */
  markdown?: MarkdownConfig;
  /** Typographic conventions applied to the text as it is read (#1965):
   *  the quotation marks straight quotes become (`quotes`). */
  typography?: TypographyConfig;
  /** The versions of the book (#1960): the axes its text varies on
   *  (audience, region, product…), named variants, the active one and the
   *  run's output. The Markdown marks content with `:::when{…}`,
   *  `:when[…]{…}` and `when="…"`. */
  conditions?: ConditionsConfig;
  /** The book's variables (#1960), printed by `:var{name}` and
   *  `{var.name}`; a value may depend on an axis (`$by`). */
  variables?: VariablesConfig;
  /** How glossary uses read and lists are set (#1961). The entries are
   *  written in the Markdown (`:::terms`), cited with `:gls{id}` and
   *  listed by `:::glossary`. */
  glossary?: GlossaryConfig;
  /** A family that sets the characters the text's own fonts have no glyph
   *  for: mathematical letters and operators (∪, ℵ, ∀), Greek
   *  in a Latin face, arrows. Every font of the document lists it after
   *  its own family, so the canvas, the PDF and the HTML and EPUB draw
   *  those characters in it rather than in a face the system picks, or
   *  as an empty box in the PDF. `'Noto Sans Math'` covers most
   *  mathematics. The family is loaded with the text's; it draws for
   *  every weight and slant. Unset: no such family. */
  symbolFont?: string;
  /** East Asian typography: line breaking and justification of Chinese,
   *  Japanese and Korean text (see {@link CjkConfig}). */
  cjk?: CjkConfig;
  /** Line numbers in the margin, for verse or for every line of the text
   *  (#621). Off by default. */
  lineNumbers?: LineNumbersConfig;
  /** Code listings (fenced and indented code blocks) and inline code
   *  (#624). */
  codeStyle?: CodeStyleConfig;
  header?: HeaderFooterSlot;
  footer?: HeaderFooterSlot;

  /** Document language, a BCP 47 tag (see {@link LocaleTag}). The fallback
   *  hyphenation locale when `bodyText.hyphenation.locale` is not explicitly
   *  set, the language of the table continuation strings
   *  (`tableStyle.continuedSuffix` / `continuesMarker`) when those are not
   *  set, and of the built-in resource types (Figure / Table) when
   *  {@link resourceTypes} is not set. Built-in strings exist for the
   *  bundled hyphenation languages; any other language gets the English
   *  ones. Defaults to `'en-us'`. */
  locale?: LocaleTag;

  /** The base direction of the document's text. `'rtl'` sets paragraphs
   *  right to left (Arabic, Hebrew, Persian, Urdu), `'ltr'` left to right;
   *  `'auto'` (the default) takes it from the script of the document
   *  language ({@link locale}, else the hyphenation locale): right to left
   *  for a language written in Arabic, Hebrew, Syriac, Thaana, N'Ko, Adlam
   *  or another right-to-left script (`directionOf`), else left to right.
   *  A right-to-left document is bound on the right when `page.binding` is
   *  `'auto'`. A block sets its own with `{dir=ltr}` / `{dir=rtl}` (a
   *  heading, a `:::` container), a run of text with `:ltr[…]` /
   *  `:rtl[…]`; inside a paragraph the order of mixed text follows the
   *  Unicode Bidirectional Algorithm (`bidi.ts`). Any other value counts
   *  as `'auto'` and is reported (`unknownConfigValue`). */
  direction?: DocumentDirection;
  /** The digits of every number the engine writes — page numbers (and the
   *  page labels of the contents, the index and page references), ordered
   *  list and footnote numbers, heading, chapter and resource counters, the
   *  `{h1}` and `{n}` of a figure number, `{totalPages}`,
   *  `{numberDecimal}`: `'latn'` 0–9, `'arab'` ٠–٩, `'arabext'` ۰–۹. Only
   *  numbers in the decimal format change (`decimal`, the lists'
   *  `arabic`, or no format at all); a format the author names —
   *  `lower-roman`, `arabic-indic`, `persian` — prints as named, and the
   *  author's own text is never rewritten. Default `'auto'`: the digits of
   *  {@link locale} (`defaultNumeralsFor`) — `'arab'` for Arabic (`ar`,
   *  `ar-EG`, `ar-SA`…) but `'latn'` in the Maghreb (`ar-MA`, `ar-DZ`,
   *  `ar-TN`, `ar-LY`, `ar-MR`, `ar-EH`), `'arabext'` for Persian, Pashto
   *  and the Urdu of India, `'latn'` for every other language; a tag that
   *  names its digits (`ar-MA-u-nu-arab`) has them. */
  numerals?: NumeralsSetting;

  debug?: DebugConfig;

  htmlViewer?: HtmlViewerConfig;

  /** The space between the pages in the Sandbox's Canvas (#1002): between
   *  the two pages of a pair, and between one row and the next. A viewer
   *  setting, like {@link htmlViewer}: it never changes a page. */
  canvasViewer?: CanvasViewerConfig;

  /** The 3D book viewer (`postext-folio`): paper, binding, surface, light. */
  folio?: FolioConfig;

  /** The book's print production (#1666): its versions (binding, flaps,
   *  ISBN), the binding and paper profiles they name, and its collection.
   *  The book's own, never part of a design, and out of every layout: the
   *  print covers of `postext/production` read it. */
  production?: ProductionConfig;

  /** The design of the book's print covers (#1667): grounds, pictures,
   *  movable elements, effects, logos and finishes placed by zone, so they
   *  follow every version's sheet. A design part of its own; out of every
   *  layout of the book. The cover's text is its Markdown. */
  cover?: CoverConfig;

  /** Die-cuts (#1565): holes through one or many leaves, rounded corners,
   *  a shaped book. Part of the layout (text wraps around a hole); the PDF
   *  strokes the die line on its own plate (`print.dieLine`). */
  dieCuts?: DieCutsConfig;

  /** Comic pages (`:::page`): panel grid, panel and balloon styles,
   *  lettering, cast. */
  comics?: ComicsConfig;
  /** Page templates (composed pages, #846): named frames, groups and
   *  decoration that a `::::page{template="…"}` fence pours its Markdown
   *  into, slot by slot. Validated (see `validatePageTemplates`): a
   *  template's warnings carry a JSON-pointer `path`. */
  pageTemplates?: PageTemplate[];
  /** Chapter styles: named designs a chapter takes by naming one in its
   *  front matter (`chapterStyle: appendix`). Each is an override of this
   *  configuration, merged over it as a language's layer is
   *  (`mergeConfigLayers`): columns and margins, typography and styles,
   *  colours, running heads and folios may all differ from chapter to
   *  chapter. The trim size, the resolution, the cut lines and the binding
   *  stay the book's. */
  chapterStyles?: ChapterStyleConfig[];
  /** Named styles of the labels set at a picture's anchors (`::label`,
   *  `ResourceAnchor.style`). */
  labelStyles?: LabelStyle[];
  /** Named frame looks (#1089): colours (and the body's tracking) a
   *  `:::frame{slot="…" look="<id>"}` piece lays over its frame's style
   *  and template look, so each item of a repeating grid can wear its own.
   *  Validated as a frame's `look`; an id no entry has is the content
   *  warning `lookUnknown`. */
  frameLooks?: FrameLookEntry[];
  /** For hosts whose page is not a leaf (the Sandbox's HTML viewer lays
   *  the book out on pages a screen wide and a scroll tall, #1045): a
   *  composed page (`::::page{template}`) is laid out on this leaf instead
   *  — the print page's size and margins —, on a page of the leaf's own
   *  size, so its frames keep the print geometry (a frame anchored to the
   *  foot sits at the leaf's foot, not a scroll further down). The host
   *  scales that page to the screen. Not saved with a document. */
  composedViewerLeaf?: ComposedViewerLeafConfig;

  pdfGeneration?: PdfGenerationConfig;

  /** How postext-epub writes the file (#1882): pictures made lighter for
   *  the EPUB, and the report of its weight with the store's delivery fee.
   *  Layout ignores it. */
  epubGeneration?: EpubGenerationConfig;

  /** How the braille edition is written (#1977): code, grade, cells per
   *  line, lines per page and the code of the formulas. `renderToBrf`
   *  (`postext/braille`) reads it; layout ignores it. */
  braille?: BrailleConfig;

  /** Print production: PDF/X, output profile, black, preflight. */
  print?: PrintConfig;

  /** The contrast check: level, rendition, reversed text. */
  contrast?: ContrastConfig;

  /** Checks of the configuration itself (#849): the content check of the
   *  design texts (`contentInConfig`). Layout ignores them. */
  checks?: ChecksConfig;

  colorPalette?: ColorPaletteEntry[];

  /** User-provided font families. Referenced the same way as Google Fonts:
   *  set `bodyText.fontFamily` (or any other font-family field) to the
   *  family's `name`. Custom fonts take precedence over a same-named
   *  Google Font. Binary data is stored out-of-band (IndexedDB in the
   *  sandbox) and referenced by `fileId`. */
  customFonts?: CustomFontFamily[];

  /** Families set from a variable font at chosen axis values (#2015): a
   *  named instance (`'Condensed'`) and axis values (`wdth`, `GRAD`…),
   *  used by name wherever a family goes (`bodyText.fontFamily: 'Roboto
   *  Flex Condensed'`). The weight follows the text and the optical size
   *  (`opsz`) the size it is set at, unless `axes` pins them; the PDF
   *  embeds static instances, so it needs no variable-font support. */
  fontVariations?: FontVariationFamily[];

  /** User-definable resource categories (figures, tables, etc.) that drive
   *  typed numbering, caption prefixes, and inline references. Defaults to
   *  the built-in 'figure', 'table' and 'video' types when unset (a list
   *  with no 'video' type still numbers video resources typed `video` with
   *  the built-in one), localised to the
   *  document language (`defaultResourceTypes(locale)`, where the language is
   *  {@link locale}, else `bodyText.hyphenation.locale`, else English). */
  resourceTypes?: ResourceType[];
}

/** One chapter style (`PostextConfig.chapterStyles`). */
export interface ChapterStyleConfig {
  /** What a chapter's front matter names (`chapterStyle: <id>`). */
  id: string;
  /** A name to show for it. */
  name?: string;
  /** The settings it changes, as a language's layer changes them. */
  config: ConfigOverride;
}
