/**
 * The px size a CSS font shorthand names (`"italic 600 11.5px Lora"` →
 * 11.5), read in one pass without a regular expression: font strings
 * reach these calls from documents and hosts.
 */
export function fontPx(font: string | undefined): number | undefined {
  if (!font) return undefined;
  const at = font.indexOf('px');
  for (let end = at; end >= 0; end = font.indexOf('px', end + 2)) {
    let start = end;
    while (start > 0 && isNumberChar(font.charCodeAt(start - 1))) start--;
    if (start < end) {
      const v = Number(font.slice(start, end));
      if (Number.isFinite(v) && v > 0) return v;
    }
  }
  return undefined;
}

function isNumberChar(c: number): boolean {
  return (c >= 48 && c <= 57) || c === 46;
}

/** The family list after the size in a CSS font shorthand, and whether its
 *  style and weight words ask for italic or bold. */
export function fontParts(font: string): { size?: number; family?: string; weight?: string; style?: string } {
  const words = font.trim().split(/\s+/);
  const i = words.findIndex((w) => w.endsWith('px') && fontPx(w) !== undefined);
  if (i < 0) return {};
  const lead = words.slice(0, i);
  const weight = lead.find((w) => w === 'bold' || /^[1-9]00$/.test(w));
  const style = lead.find((w) => w === 'italic' || w === 'oblique');
  const family = words.slice(i + 1).join(' ');
  return { size: fontPx(words[i]), ...(family ? { family } : {}), ...(weight ? { weight } : {}), ...(style ? { style } : {}) };
}
