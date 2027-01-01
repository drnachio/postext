// The checkout tests the 1.x serializer and its JS cache. The packaged
// suite exercises the same public calls on the installed WASM drawing.
export const packagedFormulaTests =
  (globalThis as unknown as { process: { env: Record<string, string | undefined> } }).process.env.POSTEXT_TEST_PACKAGE === '1';
