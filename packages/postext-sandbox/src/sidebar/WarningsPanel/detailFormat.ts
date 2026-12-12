// Small number and text helpers of the Checks panel's detail lines.

/** A percentage with at most one decimal (`112.5`). */
export function formatPercent(n: number): string {
  return String(Math.round(n * 10) / 10);
}

/** The start of a long text, with an ellipsis. */
export function clip(text: string, max: number): string {
  return text.length > max ? `${text.slice(0, max - 1)}…` : text;
}
