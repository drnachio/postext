// Dates as JATS writes them: day, month and year in their own elements,
// and the whole date in `@iso-8601-date`.

import { el } from '../xml.js';

/** `<name attrs iso-8601-date><day/><month/><year/></name>` from an ISO
 *  date (`2026`, `2026-05`, `2026-05-03`). */
export function dateXml(name: string, iso: string, a: Record<string, string | undefined> = {}): string {
  const [y, m, d] = iso.split('-');
  const inner = (d ? el('day', undefined, d) : '') + (m ? el('month', undefined, m) : '') + el('year', undefined, y ?? iso);
  return el(name, { ...a, 'iso-8601-date': iso }, inner);
}
