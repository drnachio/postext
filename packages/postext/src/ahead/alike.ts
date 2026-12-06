// Whether two laid-out values are the same, to the precision a layout
// repeats itself at another place of a page (#1792).

const EPS = 1e-6;

export const near = (a: number, b: number): boolean => Math.abs(a - b) <= EPS;

/** Deep equality, numbers compared within a millionth of a pixel, the
 *  members named in `skip` left out at every depth. */
export function alike(a: unknown, b: unknown, skip?: ReadonlySet<string>): boolean {
  if (a === b) return true;
  if (typeof a === 'number' && typeof b === 'number') return near(a, b);
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return false;
  if (Array.isArray(a)) {
    if (!Array.isArray(b) || a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) if (!alike(a[i], b[i], skip)) return false;
    return true;
  }
  if (Array.isArray(b)) return false;
  const ao = a as Record<string, unknown>;
  const bo = b as Record<string, unknown>;
  let count = 0;
  for (const key in ao) {
    if (skip?.has(key)) continue;
    if (ao[key] === undefined) continue;
    count++;
    if (!alike(ao[key], bo[key], skip)) return false;
  }
  for (const key in bo) if (!skip?.has(key) && bo[key] !== undefined) count--;
  return count === 0;
}
