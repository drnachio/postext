# postext-citeproc

Citation formatting for [Postext](https://postext.dev): the citations a Postext document writes in Pandoc's syntax (`[@garcia2020, p. 33]`, `@garcia2020`) are formatted in a CSL style — APA, Chicago, MLA, IEEE, Vancouver, ISO 690, GB/T 7714, SIST 02, OSCOLA… — and the bibliography is built from the document's references.

```ts
import 'postext-citeproc/register';
import { buildDocument, initLineBreaker } from 'postext';

await initLineBreaker(); // Once before synchronous calls in a browser.

const doc = buildDocument({ markdown }, { citations: { style: 'ieee' } });
```

`postext-citeproc/register` registers the engine with every bundled style and locale. To load it only when a document cites, hand Postext a loader instead (its layout worker calls it before such a build):

```ts
import { setCitationEngineLoader } from 'postext';
setCitationEngineLoader(() => import('postext-citeproc/register'));
```

## What is bundled

- **Styles** (`citations.style`): `apa`, `chicago-author-date`, `harvard-cite-them-right`, `iso690-author-date-en`, `iso690-author-date-es`, `china-national-standard-gb-t-7714-2025-author-date`, `china-national-standard-gb-t-7714-2015-author-date`, `gost-r-7-0-5-2008`, `modern-language-association`, `ieee`, `elsevier-vancouver`, `american-medical-association`, `nature`, `iso690-numeric-en`, `china-national-standard-gb-t-7714-2025-numeric`, `china-national-standard-gb-t-7714-2015-numeric`, `gost-r-7-0-5-2008-numeric`, `sist02`, `chicago-notes-bibliography`, `oscola`, `china-national-standard-gb-t-7714-2025-note`, `china-national-standard-gb-t-7714-2015-note`. Any other CSL style can be passed whole (`citations.style: 'custom'`, `citations.customStyle: '<style …>'`).
- **Locales**: en-US, en-GB, es-ES, fr-FR, de-DE, it-IT, pt-PT, pt-BR, ca-AD, nl-NL, el-GR, ru-RU, uk-UA, bg-BG, sr-Cyrl-RS, sr-Latn-RS, mn-MN, zh-CN, zh-TW, ja-JP, ar.
- `postext-citeproc/catalog`: the style list alone (names, citation system, fields), for a picker that should not load the engine.

## Licences

This package is MIT. Its processor uses the Rust engine in the `postext` peer.
The checkout can run the old formatter for comparison. Published packages
do not install `citeproc-js` or a separate copy of the WASM engine. The bundled styles and locales are from the [Citation Style Language](https://citationstyles.org/) project, CC BY-SA 3.0. See `THIRD_PARTY_LICENSES.md`.
