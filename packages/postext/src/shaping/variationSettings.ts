/** The axes of a CSS `font-variation-settings` value (a variation family,
 *  #2015), as tag and value pairs. */
export function variationSettings(value: string | undefined): (readonly [tag: string, value: number])[] {
  if (!value || value === 'normal') return [];
  const out: (readonly [tag: string, value: number])[] = [];
  for (const m of value.matchAll(VARIATION)) {
    const v = Number(m[3]);
    if (Number.isFinite(v)) out.push([m[2]!, v]);
  }
  return out;
}

const VARIATION = /(["'])([\x20-\x7e]{4})\1\s+(-?[\d.]+)/g;
