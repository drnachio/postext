// Writes the viewer's stylesheet beside the build, for hosts that load it
// as a file (`postext-viewer/styles.css`) and make the viewer with
// `injectStyles: false`. The text is the one the viewer injects.
import { writeFileSync } from 'node:fs';

const { viewerStyles } = await import(new URL('../dist/styles.js', import.meta.url).href);
writeFileSync(new URL('../dist/styles.css', import.meta.url), viewerStyles);
