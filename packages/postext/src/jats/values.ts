// Public vocabulary and the small lookups used in delivery packages.
import type { CreditRole } from '../article/types.js';
import type { CslDate } from '../citations/types.js';

/** CRediT terms as NISO lists them (https://credit.niso.org). */
export const CREDIT_TERMS: Record<CreditRole, string> = {
  conceptualization: 'Conceptualization', 'data-curation': 'Data curation', 'formal-analysis': 'Formal analysis',
  'funding-acquisition': 'Funding acquisition', investigation: 'Investigation', methodology: 'Methodology',
  'project-administration': 'Project administration', resources: 'Resources', software: 'Software',
  supervision: 'Supervision', validation: 'Validation', visualization: 'Visualization',
  'writing-original-draft': 'Writing – original draft', 'writing-review-editing': 'Writing – review & editing',
};

const MEDIA: Record<string, string> = {
  png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp',
  svg: 'image/svg+xml', tif: 'image/tiff', tiff: 'image/tiff', psd: 'image/vnd.adobe.photoshop', avif: 'image/avif', bmp: 'image/bmp',
};

export const mediaTypeOf = (ext: string): string => MEDIA[ext.toLowerCase()] ?? 'application/octet-stream';

export const str = (v: unknown): string | undefined => (typeof v === 'string' && v.trim() ? v.trim() : typeof v === 'number' ? String(v) : undefined);

/** The year, month and day of a CSL date. */
export function dateParts(d: CslDate | undefined): { year?: string; month?: string; day?: string } {
  const p = d?.['date-parts']?.[0];
  if (p && p[0] !== undefined) {
    const pad = (n: number | string | undefined) => (n === undefined ? undefined : String(n).padStart(2, '0'));
    return { year: String(p[0]), ...(p[1] !== undefined ? { month: pad(p[1]) } : {}), ...(p[2] !== undefined ? { day: pad(p[2]) } : {}) };
  }
  const lit = str(d?.literal) ?? str(d?.raw);
  const y = lit?.match(/\d{4}/)?.[0];
  return y ? { year: y } : {};
}
