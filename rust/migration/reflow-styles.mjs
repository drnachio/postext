// Style sheet and text of the reflowable EPUB of 1.x, one JSON request a line.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { renderToEpub } from '../../packages/postext-epub/dist/index.js';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p = await load('postext');
const shaping = await load('postext/shaping');
await shaping.measureWithFontFiles({});
for (const [family, prefix] of [['EB Garamond', 'EBGaramond'], ['Open Sans', 'OpenSans']])
  for (const suffix of ['400', '400i', '700', '700i'])
    shaping.noteMeasuredFace(family, parseInt(suffix), suffix.endsWith('i') ? 'italic' : 'normal',
      readFileSync(new URL(`../../packages/postext-cli/fonts/${prefix}-${suffix}.ttf`, import.meta.url)));
for (const line of readFileSync(0, 'utf8').split('\n').filter(Boolean)) {
  const v = JSON.parse(line);
  const doc = p.buildDocument({ markdown: v.markdown, resources: v.resources }, { locale: v.locale, ...v.config });
  const file = await renderToEpub([doc], {
    layout: 'reflowable',
    metadata: { title: 'Reflow', language: v.locale, modified: new Date(Date.UTC(2026, 0, 1)) },
    resourceBytes: id => (v.files?.[id] ? { bytes: new TextEncoder().encode(v.files[id]), mediaType: 'image/svg+xml' } : undefined),
  });
  console.log(JSON.stringify({ key: v.key, epub: Buffer.from(file).toString('base64') }));
}
