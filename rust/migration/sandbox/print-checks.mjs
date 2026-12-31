// Compare the worker's findings to the page-based API with the same
// print profile, files and printed revision. Never refresh a reference.
import assert from 'node:assert/strict';
import { isDeepStrictEqual } from 'node:util';
import { load } from './host.mjs';

const {
  bitmapInfo, embeddedIccProfile, officeMarginIssues, parseIccProfile,
  preflightDocument, resolvePrintConfig, svgSpotInks,
} = await load('postext', 'index');
const { bitmapColor } = await load('postext-sandbox', 'print/preflightInputs');
const { printTransform } = await load('postext-sandbox', 'print/printSetup');

// The same rounding as the native preflight probe.
const round = value => JSON.parse(JSON.stringify(value, (_, n) =>
  typeof n === 'number' ? Math.round(n * 1e5) / 1e5 : n));

function inputs(resources, files) {
  const pictures = new Map(), inks = new Map();
  for (const { bitmap, svg } of resources) {
    if (bitmap) {
      const file = files.get(bitmap.fileId);
      if (!file) continue;
      const original = bitmap.printFileId && files.get(bitmap.printFileId);
      const color = bitmapColor(original || file);
      const size = bitmapInfo(file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength));
      let profile;
      if (!original && color === 'cmyk') {
        const embedded = embeddedIccProfile(file);
        if (embedded) {
          const parsed = parseIccProfile(embedded);
          profile = { hash: parsed.hash, name: parsed.description || 'ICC' };
        }
      }
      pictures.set(bitmap.fileId, { size, color, profile });
    }
    const source = svg && files.get(svg.fileId);
    if (source) inks.set(svg.fileId, svgSpotInks(new TextDecoder().decode(source)).map(i => i.name));
  }
  return {
    imageSize: id => pictures.get(id)?.size, imageColor: id => pictures.get(id)?.color,
    imageProfile: id => pictures.get(id)?.profile, svgInks: id => inks.get(id),
  };
}

export async function compareChecks(handle, job, scope) {
  const result = await handle.printPdf({ ...job, document: true, checks: scope });
  return comparePageChecks(result, job, scope);
}

export function comparePageChecks(result, { source, config, resourceBytes, outputProfile }, scope) {
  const { checks, document: doc, pages, bytes } = result;
  assert.equal(checks.pageIndexOffset, doc.pageIndexOffset ?? 0);
  assert.deepEqual(checks.pageNumbers, doc.pages.map(p => p.pageNumberValue));
  assert.equal(checks.pageNumbers.length, pages);
  const print = resolvePrintConfig(config.print);
  const resources = source.resources ?? source.content?.resources ?? [];
  const previous = scope === 'office'
    ? officeMarginIssues(doc, { print })
    : preflightDocument(doc, {
      print, resources, cmyk: scope === 'cmyk', ...inputs(resources, resourceBytes),
      transform: outputProfile && printTransform(parseIccProfile(outputProfile), print),
    });
  const a = round(previous), b = round(checks.issues);
  const changes = [];
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    if (!isDeepStrictEqual(a[i], b[i])) changes.push({ i, before: a[i], after: b[i] });
  }
  return { changes, pages, bytes: bytes.length, issues: b.length, before: a.length };
}
