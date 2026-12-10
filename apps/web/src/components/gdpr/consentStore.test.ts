import { afterEach, describe, expect, it, vi } from "vitest";

/**
 * A browser stand-in whose cookie jar follows the rules that broke the
 * banner in a frame (#1938): a third-party frame refuses `SameSite=Lax`
 * cookies; `blockAll` refuses every cookie (third-party cookies off, or a
 * browser without partitioned cookies).
 */
function stubBrowser({ framed = false, https = true, blockAll = false, storage = true } = {}) {
  const jar = new Map<string, string>();
  const written: string[] = [];
  const local = new Map<string, string>();
  const self = {};
  vi.stubGlobal("location", { protocol: https ? "https:" : "http:", search: "" });
  vi.stubGlobal("document", {
    get cookie() {
      return [...jar].map(([k, v]) => `${k}=${v}`).join("; ");
    },
    set cookie(line: string) {
      written.push(line);
      if (blockAll) return;
      if (framed && /SameSite=Lax/i.test(line)) return;
      const [pair, ...attrs] = line.split(";");
      const [name, value] = pair.split("=");
      const expires = attrs.find((a) => a.startsWith("expires="));
      if (expires && Date.parse(expires.slice(8)) <= Date.now()) jar.delete(name);
      else jar.set(name, value);
    },
  });
  const localStorage = {
    getItem: (k: string) => {
      if (!storage) throw new Error("SecurityError");
      return local.get(k) ?? null;
    },
    setItem: (k: string, v: string) => {
      if (!storage) throw new Error("SecurityError");
      local.set(k, v);
    },
    removeItem: (k: string) => {
      if (!storage) throw new Error("SecurityError");
      local.delete(k);
    },
  };
  vi.stubGlobal("window", { self, top: framed ? {} : self, location: { search: "" }, localStorage });
  return { jar, written, local };
}

async function load() {
  vi.resetModules();
  return import("./consentStore");
}

const REJECT = { necessary: true, analytics: false, marketing: false } as const;
const ACCEPT = { necessary: true, analytics: true, marketing: true } as const;

afterEach(() => vi.unstubAllGlobals());

describe("cookie banner choice (#1938)", () => {
  it("keeps the first-party cookie as it was", async () => {
    const { written, local } = stubBrowser();
    const store = await load();
    expect(store.readConsentRaw()).toBeNull();
    expect(store.writeConsent(ACCEPT)).toBe("cookie");
    expect(written[0]).toMatch(/;SameSite=Lax;Secure$/);
    expect(store.parseConsent(store.readConsentRaw())).toEqual(ACCEPT);
    expect(local.size).toBe(0);
  });

  it("writes a partitioned cookie in another site's frame", async () => {
    const { written } = stubBrowser({ framed: true });
    const store = await load();
    expect(store.writeConsent(REJECT)).toBe("cookie");
    expect(written[0]).toMatch(/;SameSite=None;Secure;Partitioned$/);
    expect(store.parseConsent(store.readConsentRaw())).toEqual(REJECT);
  });

  it("falls back to local storage when the frame gets no cookie", async () => {
    const { local } = stubBrowser({ framed: true, blockAll: true });
    const store = await load();
    expect(store.writeConsent(ACCEPT)).toBe("storage");
    expect(local.has(store.CONSENT_COOKIE)).toBe(true);
    expect(store.parseConsent(store.readConsentRaw())).toEqual(ACCEPT);
    // A later load of the same frame still finds it.
    const again = await load();
    expect(again.parseConsent(again.readConsentRaw())).toEqual(ACCEPT);
  });

  it("still closes the banner with no cookie and no storage", async () => {
    stubBrowser({ framed: true, blockAll: true, storage: false });
    const store = await load();
    expect(store.writeConsent(REJECT)).toBe("memory");
    expect(store.parseConsent(store.readConsentRaw())).toEqual(REJECT);
  });

  it("over plain HTTP in a frame stays Lax (Secure needs HTTPS)", async () => {
    const { written } = stubBrowser({ framed: true, https: false });
    const store = await load();
    expect(store.writeConsent(REJECT)).toBe("storage");
    expect(written[0]).toMatch(/;SameSite=Lax$/);
  });

  it("clears every copy", async () => {
    stubBrowser({ framed: true, blockAll: true });
    const store = await load();
    store.writeConsent(ACCEPT);
    store.clearConsent();
    expect(store.readConsentRaw()).toBeNull();
  });

  it("reads only the two choices from what was stored", async () => {
    const { parseConsent } = await load();
    expect(parseConsent('{"analytics":true,"marketing":"yes","timestamp":"x"}')).toEqual({
      necessary: true,
      analytics: true,
      marketing: false,
    });
    expect(parseConsent("not json")).toBeNull();
    expect(parseConsent("null")).toBeNull();
  });
});
