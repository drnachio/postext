import { describe, expect, it } from "vitest";
import { readKit } from "./sources.ts";

// The cyrillic kit block in Node: Fontsource's API from fixtures, the woff2
// "bytes" are their URLs (#1747).

const META: Record<string, unknown> = {
  "pt-serif": { subsets: ["cyrillic", "cyrillic-ext", "latin", "latin-ext"], weights: [400, 700], styles: ["italic", "normal"] },
  bangers: { subsets: ["latin", "latin-ext"], weights: [400], styles: ["normal"] },
};
const ITALIC_CSS = "@font-face { font-weight: 400; } @font-face { font-weight: 700; }";

const response = (body: unknown, ok = true) => ({
  ok,
  json: async () => body,
  text: async () => String(body),
  arrayBuffer: async () => new TextEncoder().encode(String(body)).buffer as ArrayBuffer,
});

interface Kit {
  kitCyrillicFonts(fonts: unknown, latin?: string[]): { resolve(family: string, weight: number, style: string, request: { text: string }): Promise<{ source: string; unicodeRange: string }[]> };
  cyrillicPdfProvider(family: string, weight: number, style: string, request: { codePoints: Set<number> }): Promise<Uint8Array | (Uint8Array & { unicodeRange: string; order: number })[]>;
}

function kit(): Kit {
  const blocks = readKit();
  const fetch = async (url: string) => {
    const api = /api\.fontsource\.org\/v1\/fonts\/(.+)$/.exec(url);
    if (api) return response(META[api[1]!], api[1]! in META);
    if (url.endsWith("latin-italic.css")) return response(ITALIC_CSS);
    return response(url);
  };
  return new Function("fetch", "decompressWoff2", "document", "kitStatus", "kitFail",
    `${blocks.fonts}\n${blocks.pdf}\n${blocks.cyrillic}\nreturn { kitCyrillicFonts, cyrillicPdfProvider };`)(
    fetch, (b: Uint8Array) => b, {}, () => {}, () => {}) as Kit;
}
const points = (text: string) => ({ codePoints: new Set([...text].map((ch) => ch.codePointAt(0)!)) });
const subset = (source: string) => /pt-serif-(.+)-\d+-\w+\.woff2$/.exec(source)![1];

describe("kit block cyrillic", () => {
  it("adds the Cyrillic files a text needs after the others", async () => {
    const { resolve } = kit().kitCyrillicFonts({});
    const files = async (text: string) => (await resolve("PT Serif", 400, "normal", { text })).map((f) => subset(f.source));
    expect(await files("Plain café")).toEqual(["latin"]);
    expect(await files("Война и мир № 5, за́мок")).toEqual(["latin", "cyrillic"]);
    expect(await files("Ғылым таппай мақтанба")).toEqual(["latin", "cyrillic", "cyrillic-ext"]);
    expect(await files("Žižka и мир")).toEqual(["latin", "latin-ext", "cyrillic"]);
  });

  it("fails on a family with no Cyrillic, unless it sets Latin alone", async () => {
    await expect(kit().kitCyrillicFonts({}).resolve("Bangers", 400, "normal", { text: "Бах" })).rejects.toThrow("no Cyrillic letters");
    expect(await kit().kitCyrillicFonts({}, ["Bangers"]).resolve("Bangers", 400, "normal", { text: "Бах" })).toHaveLength(1);
  });

  it("gives the PDF the same files, marked with their range and place", async () => {
    const files = await kit().cyrillicPdfProvider("PT Serif", 400, "italic", points("Aж"));
    expect((files as { unicodeRange: string; order: number }[]).map((f) => [f.unicodeRange.split(",")[0], f.order])).toEqual([["U+0000-00FF", 0], ["U+0301", 1]]);
    expect(await kit().cyrillicPdfProvider("PT Serif", 400, "normal", points("A"))).toBeInstanceOf(Uint8Array);
  });
});
