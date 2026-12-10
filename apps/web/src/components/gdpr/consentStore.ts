import { getCookie, setCookie } from "@/lib/cookies";

/**
 * Where the cookie-banner choice is kept. The cookie comes first. When the
 * browser refuses it (the site in another site's frame with third-party
 * cookies blocked, #1938), the choice goes to local storage, which browsers
 * keep per embedding site, and to memory for the rest of the visit, so the
 * banner's buttons always close it.
 */

export const CONSENT_COOKIE = "postext_consent";
const CONSENT_EXPIRY_DAYS = 365;

export interface ConsentState {
  necessary: true;
  analytics: boolean;
  marketing: boolean;
}

let memoryRaw: string | null = null;

function storageGet(): string | null {
  try {
    return window.localStorage.getItem(CONSENT_COOKIE);
  } catch {
    return null;
  }
}

function storageSet(value: string | null): boolean {
  try {
    if (value === null) window.localStorage.removeItem(CONSENT_COOKIE);
    else window.localStorage.setItem(CONSENT_COOKIE, value);
    return true;
  } catch {
    return false;
  }
}

/** The stored choice as written (JSON), or null when none was made. */
export function readConsentRaw(): string | null {
  return getCookie(CONSENT_COOKIE) || storageGet() || memoryRaw;
}

export function parseConsent(raw: string | null): ConsentState | null {
  if (!raw) return null;
  try {
    const value = JSON.parse(raw) as Partial<ConsentState> | null;
    if (!value || typeof value !== "object") return null;
    return {
      necessary: true,
      analytics: value.analytics === true,
      marketing: value.marketing === true,
    };
  } catch {
    return null;
  }
}

/** Where a choice was kept: the cookie, local storage, or only memory. */
export type ConsentStore = "cookie" | "storage" | "memory";

export function writeConsent(consent: ConsentState, now = new Date()): ConsentStore {
  const value = JSON.stringify({ ...consent, timestamp: now.toISOString() });
  memoryRaw = value;
  if (setCookie(CONSENT_COOKIE, value, CONSENT_EXPIRY_DAYS)) {
    storageSet(null);
    return "cookie";
  }
  return storageSet(value) ? "storage" : "memory";
}

export function clearConsent(): void {
  memoryRaw = null;
  setCookie(CONSENT_COOKIE, "", 0);
  storageSet(null);
}
