// Test setup (vitest.config.ts) for the block measures kept from one
// placement pass to the next (#1824, `measureContentBlock/kept.ts`). What is
// kept is frozen, so a write to something its copies share throws in the
// test that reaches it; so are the settings a box derives from its style
// (`calloutLayout/plan.ts`) and the spans read from a cell or a caption
// (`parse/inlineSnippet.ts`), which every pass reads from the same
// objects. With POSTEXT_KEPT_MEASURES_CHECK=1, every measure
// taken from the kept ones is made again and must be the same, or the test
// that asked for it fails.

const env = (globalThis as { process?: { env: Record<string, string | undefined> } }).process?.env;
(globalThis as { __postextKeptMeasuresCheck?: unknown }).__postextKeptMeasuresCheck = {
  again: env?.POSTEXT_KEPT_MEASURES_CHECK === '1',
  differ(what: string, kept: string, fresh: string): never {
    let at = 0;
    while (at < kept.length && kept[at] === fresh[at]) at++;
    throw new Error(`KEPT-MEASURE differs at ${at} for ${what}\nkept:  ${kept.slice(Math.max(0, at - 80), at + 120)}\nfresh: ${fresh.slice(Math.max(0, at - 80), at + 120)}`);
  },
};
