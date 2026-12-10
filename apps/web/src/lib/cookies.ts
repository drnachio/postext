import { isFramed } from "./embed";

/** Cookie attributes for this context. In another site's frame a `Lax`
 *  cookie is refused outright (#1938); over HTTPS it goes out as a
 *  partitioned cookie (CHIPS: kept per embedding site) instead. */
function cookieAttributes(): string {
  const https = location.protocol === "https:";
  if (isFramed() && https) return ";SameSite=None;Secure;Partitioned";
  return `;SameSite=Lax${https ? ";Secure" : ""}`;
}

/** Writes a cookie; false when the browser refused it (read back). */
export function setCookie(name: string, value: string, days: number): boolean {
  const expires = new Date(Date.now() + days * 864e5).toUTCString();
  try {
    document.cookie = `${name}=${encodeURIComponent(value)};expires=${expires};path=/${cookieAttributes()}`;
  } catch {
    // A sandboxed frame without allow-same-origin throws on document.cookie.
    return false;
  }
  return days <= 0 ? getCookie(name) === null : getCookie(name) === value;
}

export function getCookie(name: string): string | null {
  let cookies: string;
  try {
    cookies = document.cookie;
  } catch {
    return null;
  }
  const match = cookies.match(new RegExp(`(?:^|; )${name}=([^;]*)`));
  if (!match) return null;
  try {
    return decodeURIComponent(match[1]);
  } catch {
    return null;
  }
}

export function deleteCookie(name: string): void {
  try {
    document.cookie = `${name}=;expires=Thu, 01 Jan 1970 00:00:00 GMT;path=/${cookieAttributes()}`;
  } catch {
    // Nothing to delete where cookies are unavailable.
  }
}
