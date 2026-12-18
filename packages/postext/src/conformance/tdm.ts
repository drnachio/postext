// W3C TDMRep, the Text and Data Mining Reservation Protocol (#2413): the
// front matter's `tdm` key says whether the rights holder reserves text and
// data mining of the work (EU DSM Directive Art. 4, § 44b UrhG, EU AI Act
// Art. 53), and where the licensing policy is. PDF writes it in the XMP
// packet, EPUB 3 in package.opf.

/** A TDMRep declaration. */
export interface TdmReservation {
  /** `1`: the rights are reserved; `0`: they are not. */
  reservation: 0 | 1;
  /** The address of the TDM policy (HTML for people, JSON or JSON-LD for
   *  agents). Kept only with `reservation: 1`: TDMRep agents do not read a
   *  policy beside `0`. */
  policy?: string;
}

/** The XMP namespace of TDMRep (TDMRep §6.6, ends in a slash). */
export const TDMREP_XMP_NAMESPACE = 'http://www.w3.org/ns/tdmrep/';
/** The EPUB 3 `tdm` prefix's address (TDMRep §6.5, ends in a hash). */
export const TDMREP_EPUB_PREFIX = 'http://www.w3.org/ns/tdmrep#';

function reservationOf(v: unknown): 0 | 1 | undefined {
  if (v === 1 || v === true) return 1;
  if (v === 0 || v === false) return 0;
  if (typeof v === 'string') {
    const s = v.trim();
    if (s === '1') return 1;
    if (s === '0') return 0;
  }
  return undefined;
}

function policyOf(v: unknown): string | undefined {
  if (typeof v !== 'string') return undefined;
  const s = v.trim();
  if (!s) return undefined;
  try {
    const url = new URL(s);
    return url.protocol === 'http:' || url.protocol === 'https:' ? s : undefined;
  } catch {
    return undefined;
  }
}

/**
 * The TDMRep declaration of a document's front matter: `tdm:
 * { reservation: 1, policy: https://… }`, or the shorthand `tdm: 1`.
 * `reservation` takes `1`/`0` (a number, the strings `"1"`/`"0"`, or
 * `true`/`false`); any other value is a protocol error in TDMRep and the
 * whole declaration is left out. `policy` must be an http(s) address and
 * is kept only when the rights are reserved.
 */
export function readTdm(metadata: Readonly<Record<string, unknown>> | undefined): TdmReservation | undefined {
  const raw = metadata?.tdm;
  if (raw === undefined || raw === null) return undefined;
  const obj = typeof raw === 'object' && !Array.isArray(raw) ? (raw as Record<string, unknown>) : undefined;
  const reservation = reservationOf(obj ? obj.reservation : raw);
  if (reservation === undefined) return undefined;
  const policy = reservation === 1 && obj ? policyOf(obj.policy) : undefined;
  return policy ? { reservation, policy } : { reservation };
}
