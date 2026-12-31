// An SVG may name a face used nowhere else in the book. Request those
// faces from the same provider as the Canvas preview. Keep them inside
// the picture so they never enter the editor's body-text fallback list.
import { inlineSvgFonts, type Resource } from 'postext';
import { sandboxSvgFontProvider, withholdNonRedistributable } from '../../controls/media/svgFontProvider.js';

export async function supplyPictureFonts(
  resources: readonly Resource[], files: Map<string, Uint8Array>, families: Iterable<string>,
): Promise<void> {
  const present = new Set([...families].map(f => f.toLowerCase()));
  const withhold = (name: string) => present.has(name.toLowerCase()) || withholdNonRedistributable(name);
  const pictures = new Set(resources.flatMap(r => r.svg?.fileId ? [r.svg.fileId] : []));
  const decoder = new TextDecoder();
  const encoder = new TextEncoder();
  await Promise.all([...pictures].map(async id => {
    const bytes = files.get(id);
    if (!bytes) return;
    const source = decoder.decode(bytes);
    if (!source.includes('<text') && !source.includes(':text')) return;
    const svg = await inlineSvgFonts(source, sandboxSvgFontProvider(), { withhold });
    if (svg !== source) files.set(id, encoder.encode(svg));
  }));
}
