// SOURCE_DATE_EPOCH (#1963, https://reproducible-builds.org/specs/source-date-epoch/):
// the date a reproducible build writes into its files instead of the
// clock's: the PDF's creation and modification dates and the EPUB's
// dcterms:modified. The same commit then gives the same bytes.

/** The date SOURCE_DATE_EPOCH (seconds since 1970, UTC) names, or
 *  undefined when it is unset or not a whole number. */
export function sourceDate(env: Record<string, string | undefined> = process.env): Date | undefined {
  const raw = env.SOURCE_DATE_EPOCH?.trim();
  if (!raw || !/^\d+$/.test(raw)) return undefined;
  const date = new Date(Number(raw) * 1000);
  return Number.isNaN(date.getTime()) ? undefined : date;
}
