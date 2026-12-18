// What the configuration schema refuses in the site's books (#2428), book by
// book: values the engine ignores or reads otherwise than the types say (a
// paragraph style's `hyphenation` given as an object reads as on; a
// `tableStyle.bodyLineHeight` is no setting), and spellings the engine
// takes besides the typed ones (`'decimal'` for an ordered list, a group's
// `{ percent }` width). configSchemaBooks.test.ts keeps the list exact:
// fixing a book means taking its line out here.
export const KNOWN_DEPARTURES: Record<string, string[]> = {
  'bundles/postext-guide': ['/calloutStyles/#/label/letterSpacing unknown', '/calloutStyles/#/label/textTransform unknown'],
  'cookbook/abai-kazakh-anthology': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/ai-preprint-prompt-exemplars': ['/calloutStyles/#/padding/unit unknown', '/calloutStyles/#/padding/value unknown'],
  'cookbook/amendment-redline': ['/headings/levels/#/advancedDesign/marginBottom unknown'],
  'cookbook/anthology-with-bylines': ['/calloutStyles/#/titleStyle/align unknown'],
  'cookbook/arabic-workbook-rtl': ['/calloutStyles/#/body/textAlign enum'],
  'cookbook/back-of-book-index': ['/calloutStyles/#/placement enum'],
  'cookbook/book-from-chapters': ['/calloutStyles/#/placement enum'],
  'cookbook/bulaq-framed-page': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/code-listings-and-keycaps': ['/calloutStyles/#/placement enum'],
  'cookbook/colour-coded-study-highlights': ['/headings/levels/#/advancedDesign/marginBottom unknown'],
  'cookbook/cyrillic-specimen-twelve-languages': ['/headingStyles/#/advancedDesign/slot/elements/#/verticalAlign enum', '/paragraphStyles/#/hyphenation type'],
  'cookbook/gbt7714-chinese-paper': ['/calloutStyles/#/backgroundColor unknown'],
  'cookbook/greek-daily-front-page': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/greek-maths-textbook': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/hindi-story-chapter': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/homer-polytonic-facing-translation': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/kanji-numerals-and-dates': ['/resourceTypes/#/counterFormat enum'],
  'cookbook/living-newspaper-video-loops': ['/calloutStyles/#/body/textAlign enum'],
  'cookbook/magazine-three-column-feature': ['/calloutStyles/#/titleStyle/align unknown'],
  'cookbook/monotonic-greek-novel': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/musicology-mei-apparatus': ['/header/elements/#/overflow enum'],
  'cookbook/nights-ordinal-headings': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/novel-footnotes-column-foot': ['/header/elements/#/overflow enum'],
  'cookbook/org-chart-from-modules': ['/pageTemplates/#/groups/#/placement/size/width enum', '/pageTemplates/#/groups/#/placement/size/width/percent unknown'],
  'cookbook/photos-fill-short-columns': ['/header/elements/#/overflow enum'],
  'cookbook/physics-letter-two-columns': ['/resourceTypes/#/counterFormat enum'],
  'cookbook/polish-novel-chapter': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/qasida-diwan-page': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/quotation-marks-by-language': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/russian-novel-notes-by-page': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/russian-physics-textbook': ['/orderedLists/levels/#/numberFormat enum'],
  'cookbook/stepped-verse-lesenka': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/symbol-font-for-logic': ['/paragraphStyles/#/hyphenation type'],
  'cookbook/zhuyin-vertical-reader': ['/calloutStyles/#/body/textAlign enum'],
  'presets/bioquimica-feduchi': ['/parts/bodyStyle/orderedLists/numberColor unknown', '/parts/bodyStyle/orderedLists/numberFontFamily unknown', '/parts/bodyStyle/orderedLists/numberFontWeight unknown', '/pdfGeneration/bleed unknown', '/pdfGeneration/cutLines unknown', '/resourceTypes/#/caption unknown', '/tableStyle/bodyLineHeight unknown'],
  'presets/deep-sky': ['/tableStyle/bodyLineHeight unknown'],
  'presets/openstax-fisica': ['/tableStyle/bodyLineHeight unknown'],
  'presets/senales': ['/footnotes/fontFamily unknown', '/tableStyle/bodyLineHeight unknown'],
};
