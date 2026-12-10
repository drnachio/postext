import { afterEach, describe, expect, it, vi } from "vitest";

/** A tiny browser stand-in: query string, frame, session storage. */
function stubWindow({ search = "", framed = false, session = new Map<string, string>() } = {}) {
  const self = {};
  vi.stubGlobal("window", {
    location: { search },
    self,
    top: framed ? {} : self,
    sessionStorage: {
      getItem: (k: string) => session.get(k) ?? null,
      setItem: (k: string, v: string) => void session.set(k, v),
      removeItem: (k: string) => void session.delete(k),
    },
  });
  return session;
}

async function load() {
  vi.resetModules();
  return import("./embed");
}

afterEach(() => vi.unstubAllGlobals());

describe("embed mode (#1938)", () => {
  it("reads the embed query value", async () => {
    const { embedFromSearch } = await load();
    expect(embedFromSearch("")).toBeNull();
    expect(embedFromSearch("?lang=pt")).toBeNull();
    for (const on of ["?embed", "?embed=", "?embed=1", "?embed=true", "?a=b&embed=yes"]) {
      expect(embedFromSearch(on)).toBe(true);
    }
    for (const off of ["?embed=0", "?embed=false", "?embed=no", "?embed=OFF"]) {
      expect(embedFromSearch(off)).toBe(false);
    }
  });

  it("keeps the mark across a navigation that drops the query", async () => {
    const session = stubWindow({ search: "?embed=1", framed: true });
    expect((await load()).isEmbedded()).toBe(true);
    stubWindow({ search: "", framed: true, session });
    expect((await load()).isEmbedded()).toBe(true);
    stubWindow({ search: "?embed=0", framed: true, session });
    expect((await load()).isEmbedded()).toBe(false);
    stubWindow({ search: "", framed: true, session });
    expect((await load()).isEmbedded()).toBe(false);
  });

  it("is off without the query, framed or not", async () => {
    stubWindow({ framed: true });
    const embed = await load();
    expect(embed.isEmbedded()).toBe(false);
    expect(embed.isFramed()).toBe(true);
    stubWindow();
    expect((await load()).isFramed()).toBe(false);
  });

  it("treats a parent that throws on access as a frame", async () => {
    const win = { location: { search: "" }, self: {} };
    Object.defineProperty(win, "top", {
      get() {
        throw new Error("SecurityError");
      },
    });
    vi.stubGlobal("window", win);
    expect((await load()).isFramed()).toBe(true);
  });
});
