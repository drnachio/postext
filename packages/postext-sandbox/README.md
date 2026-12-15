# postext-sandbox

Interactive sandbox UI for experimenting with the [Postext](https://postext.dev/) layout engine: the [Sandbox](https://postext.dev/en/sandbox) of postext.dev, with its books and chapters, Markdown editor, Design, Resources, Fonts and Checks panels, Canvas, PDF, Folio, HTML and EPUB 3 previews (with the book's exercises answerable in the HTML and EPUB tabs), and a SCORM tab that packages the chapters and sections you pick for a learning platform.

## Install

```bash
npm install postext-sandbox postext react react-dom
```

It is also on JSR as `@postext/sandbox` (`deno add jsr:@postext/sandbox`, `npx jsr add @postext/sandbox`). Its peer dependencies are React and React DOM (>= 18) and `postext` at the Sandbox's own version: every Postext package is released at the engine's version. Optional peer dependencies unlock extra features when installed: `three` (3D Folio preview), `pdfjs-dist` (PDF resource import and PDF/A rasterization), and `hls.js` (HLS video streams in browsers without native HLS).

## Usage

```tsx
import { PostextSandbox } from 'postext-sandbox';
import 'postext-sandbox/styles.css';

export function Editor() {
  return (
    <div style={{ height: '100dvh' }}>
      <PostextSandbox locale="pt" />
    </div>
  );
}
```

- **Size.** The Sandbox fills its container: give the container a height.
- **Language.** `locale` picks the interface language (English, Spanish, Catalan, Simplified Chinese, Japanese, Arabic, Brazilian Portuguese, French, German, Italian, Greek or Russian, loaded on demand) and the edition of the built-in guide. `labels` overrides strings; `postext-sandbox/labels/<tag>` gives a language's full set.
- **Styles.** `postext-sandbox/styles.css` is a ready stylesheet scoped to the Sandbox. A Tailwind 4 app can instead `@import "postext-sandbox/theme.css"` and `@source` the package's `dist`. Colours are CSS custom properties (`--brand`, `--background`…) you can set on `:root`; dark mode follows a `dark` class on `<html>`.
- **The guide** is fetched from this release's copy on jsDelivr unless you pass `guideBundleUrl` (the file ships as `postext-sandbox/guide.postext`).
- **Workers** are found by Vite, webpack 5 and Next.js with no configuration, and started from the CDN when the package is loaded from esm.sh.

See [Embedding the Sandbox](https://postext.dev/en/docs/sandbox-embedding#standalone-usage) for every prop and live CodePen examples, and the hosted Sandbox in an `iframe` with `?embed=1`.

The sandbox component automatically loads all fonts referenced in the configuration before rendering content, preventing any flash of unstyled text (FOUT).

## Font Preloading

When using Postext outside the sandbox component, you can use the font preloading utilities to ensure fonts are loaded before rendering:

### `preloadConfigFonts(config)`

Loads all fonts referenced in a `PostextConfig` and returns a promise that resolves when they are ready.

```ts
import { preloadConfigFonts } from 'postext-sandbox';
import type { PostextConfig } from 'postext';

const config: PostextConfig = {
  bodyText: { fontFamily: 'EB Garamond' },
  headings: { fontFamily: 'Open Sans' },
};

// Wait for all config fonts to be loaded before rendering
await preloadConfigFonts(config);
```

### `loadFont(family)`

Loads a single font family from Google Fonts, or from Fontsource when Google Fonts does not have it (Commit Mono, FiraGO). Returns a promise that resolves when the font is usable.

```ts
import { loadFont } from 'postext-sandbox';

await loadFont('Playfair Display');
```

Fonts are cached — calling `loadFont` with the same family multiple times returns the same promise and does not create duplicate requests.

### `getConfigFontFamilies(config)`

Extracts all font family names referenced in a config (body text, headings, lists, and their per-level overrides).

```ts
import { getConfigFontFamilies } from 'postext-sandbox';

const families = getConfigFontFamilies(config);
// => ['EB Garamond', 'Open Sans']
```

## WebMCP

The Sandbox registers its tools for an agent in the browser through WebMCP (`document.modelContext`) unless `webmcp={false}`. `postext-sandbox/webmcp` holds only the browser side (`registerWebMcpTools`, `runTool`, `validateArgs`) and imports nothing of the Sandbox, so a host page registers its own tools with it. See [WebMCP](https://postext.dev/en/docs/webmcp).

## License

MIT
