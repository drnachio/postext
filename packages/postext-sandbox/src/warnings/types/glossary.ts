// The glossary's warnings as the engine raises them: the margin's layout
// warning (#1989) and the words written out in plain text (#1991).

/** A glossary definition the margin had no room for (`glossary.margin`):
 *  why (`reason`), and whether it was set as a footnote of the use or left
 *  out. `id` is the entry's; `page` the book page of the use. */
export type GlossaryMarginPayload = {
  kind: 'glossaryMarginUnplaced';
  id: string;
  reason: 'narrow' | 'long' | 'full' | 'vertical';
  handling: 'footnote' | 'dropped';
  page?: number;
};

/** An entry's words written out in plain text where a `:gls` use may have
 *  been meant (`glossary.checks.unmarkedUse`): `text` as the text writes
 *  it, `id` the entry it matches. Located at the words. */
export type GlossaryUnmarkedPayload = {
  kind: 'glossaryUnmarkedUse';
  id: string;
  text: string;
};
