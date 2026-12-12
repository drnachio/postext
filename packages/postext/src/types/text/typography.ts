/** The space set inside a pair of quotation marks (`QuotePairsConfig.spaceInside`):
 *  none, a narrow no-break space (U+202F, French practice) or a no-break
 *  space (U+00A0). */
export type QuoteSpacing = 'none' | 'thin' | 'nbsp';

/** The quotation marks a document's straight quotes become (#1965): the
 *  primary pair for `"…"`, the secondary pair for `'…'`, each as `[open,
 *  close]` (`['„', '“']`). `spaceInside` is the space set inside the
 *  primary pair (`« texte »`); default `'none'`. */
export interface QuotePairsConfig {
  primary: [string, string];
  secondary: [string, string];
  spaceInside?: QuoteSpacing;
}

/**
 * What becomes of the straight quotation marks the text is typed with
 * (`typography.quotes`, #1965):
 *
 * - `'keep'` (default): every `"` and `'` prints as typed, as up to postext
 *   1.126.
 * - `'auto'`: the pairs of the text's language (`locale`, a chapter
 *   style's `bodyText.hyphenation.locale`, or the `lang` a passage names,
 *   #2012): “…” and
 *   ‘…’ in English, ‘…’ and “…” in British English, „…“ and ‚…‘ in German,
 *   Czech and Slovak, „…” and «…» in Polish, « … » (with narrow no-break
 *   spaces inside) and “…” in French, «…» and “…” in Spanish, Italian,
 *   Catalan and Greek, ”…” and ’…’ in Swedish and Finnish, »…« and ›…‹ in
 *   Danish, «…» and „…“ in Russian and Ukrainian, 「…」 and 『…』 in Japanese
 *   and Traditional Chinese… A language with no pairs listed keeps its
 *   quotes as typed.
 * - `{ primary, secondary, spaceInside }`: the pairs named.
 *
 * Only `"` and `'` change: an apostrophe inside a word (`don't`, `l'eau`),
 * before a number (`'90s`) or opening a word the language shortens
 * (`'tis`, `'n'`, #2012) becomes `’`, and quotation marks typed as such stay. Inline code, maths,
 * link addresses and attributes are never touched. Every output (canvas,
 * PDF, HTML, EPUB, Word, JATS) prints the same characters.
 */
export type QuotesSetting = 'keep' | 'auto' | QuotePairsConfig;

/** Typographic conventions applied to the text as it is read (#1965). */
export interface TypographyConfig {
  quotes?: QuotesSetting;
}

/** The quotation marks a document converts its straight quotes to,
 *  resolved: present only when they change (`typography.quotes` other than
 *  `'keep'`, and a language with pairs for `'auto'`). */
export interface ResolvedQuotePairs {
  primary: [string, string];
  secondary: [string, string];
  spaceInside: QuoteSpacing;
  /** Under `quotes: 'auto'` (#2012): the language these pairs are of. A
   *  passage that names another (`:::paragraphs{lang=en}`,
   *  `:ltr[…]{lang=en}`) takes that language's pairs; pairs a book names
   *  hold everywhere. */
  language?: string;
}

export interface ResolvedTypographyConfig {
  quotes: ResolvedQuotePairs;
}
