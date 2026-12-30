// FontFaceSet is a host object. A caller may also supply coverage ranges
// without the font bytes. In those cases ask the public font queries about
// the fonts the host will actually draw. File-based layouts already have
// their findings from Rust, including the locations of missing characters.
import type { ContentWarning, VDTDocument } from '../vdt.js';
import type { PostextConfig } from '../types.js';
import { resolveDebugConfig } from '../defaults/output/debug.js';
import { documentFontFaces, faceRequestKey, fontFallbacks, type FontFaceSetLike } from '../fonts/faces.js';
import { baseFontFamily } from '../fonts/figureStyle.js';
import { coverageFamilies, glyphFallbacks, readDocumentTexts } from '../fonts/glyphFallback.js';
import { glyphFallbackPlaces } from '../fonts/glyphPlaces.js';
import { hasMeasuredFaces } from '../shaping/fontFileMeasure.js';

export function checkHostFaces(
  doc: VDTDocument, config: PostextConfig | undefined, set: FontFaceSetLike | null | undefined,
): VDTDocument {
  const ranges = coverageFamilies();
  if (ranges) for (const name of ranges) if (hasMeasuredFaces(name)) ranges.delete(name);
  if (!ranges?.size && set === undefined) return doc;
  if (!resolveDebugConfig(config?.debug).warnings.missingFont) return doc;
  // A null set only disables the host's missing-family check. Native
  // glyph reports remain available without consulting a host registry.
  const faces = set || ranges?.size ? documentFontFaces(doc) : [];
  // A dictionary supplied for one family must leave reports for unrelated
  // typefaces intact, including fonts available only inside the WASM module.
  const byHost = (f: { family: string }) => ranges?.has(baseFontFamily(f.family).toLowerCase());
  const checkRanges = ranges?.size && faces.some(byHost);
  if (!checkRanges && set === undefined) return doc;
  const before = doc.contentWarnings ?? [];
  const host: ContentWarning[] = [];
  const skip = new Set<string>();
  if (set) {
    for (const f of fontFallbacks(faces, set)) {
      if (f.reason === 'missing') skip.add(faceRequestKey(f));
      host.push({ kind: 'fontFallback', ...f });
    }
  }
  if (checkRanges) {
    const omit = new Set(skip);
    for (const face of faces) if (!byHost(face)) omit.add(faceRequestKey(face));
    const options = { skip: omit, symbolFont: config?.symbolFont?.trim() || undefined, reading: readDocumentTexts(doc) };
    for (const f of glyphFallbacks(doc, options)) host.push({ kind: 'glyphFallback', ...f });
    for (const at of glyphFallbackPlaces(doc, options)) host.push({ kind: 'glyphFallbackAt', ...at });
  }
  // Until a named face arrives, Rust can measure it with a bundled face.
  // Reports for that measuring face do not belong to a CSS consumer.
  const drawn = new Set(faces.map(faceRequestKey));
  const kept = before.filter(w => {
    if (w.kind === 'fontFallback') return set === undefined;
    if (w.kind === 'glyphFallback' || w.kind === 'glyphFallbackAt') {
      const key = faceRequestKey(w);
      return (!set && !checkRanges || drawn.has(key)) && !byHost(w) && !skip.has(key);
    }
    return true;
  });
  if (!host.length && kept.length === before.length) return doc;
  const at = kept.findIndex(w => w.kind === 'glyphFallback' || w.kind === 'glyphFallbackAt'
    || w.kind === 'duplicatePageId' || w.kind === 'duplicatePageLabel' || w.kind === 'pageLabelOutOfSequence');
  kept.splice(at < 0 ? kept.length : at, 0, ...host);
  return { ...doc, contentWarnings: kept };
}
