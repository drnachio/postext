// The detail lines of the Checks panel's GitHub-flavoured Markdown warnings
// (#1950): what a pipe table, an image, a thematic break or a link was read
// as, and the images left out.
import type { WarningPayload } from '../../warnings/types.js';
import type { SandboxLabels } from '../../types/index.js';

type GfmPayload = Extract<WarningPayload, { kind: 'gfmConverted' | 'gfmImageUnresolved' | 'gfmInlineImage' }>;

/** A GitHub-flavoured Markdown warning's detail, naming the resource a
 *  table or an image became, or the address of an image left out. */
export function gfmDetail(payload: GfmPayload, labels: SandboxLabels): string {
  if (payload.kind === 'gfmImageUnresolved') return `${payload.src} — ${labels.warningsGfmImageUnresolvedDetail}`;
  if (payload.kind === 'gfmInlineImage') return `${payload.src} — ${labels.warningsGfmInlineImageDetail}`;
  const id = payload.resourceId ?? '';
  switch (payload.construct) {
    case 'table': return labels.warningsGfmConvertedTable.replace('__id__', id);
    case 'image': return labels.warningsGfmConvertedImage.replace('__id__', id);
    case 'break': return labels.warningsGfmConvertedBreak;
    case 'referenceLink': return labels.warningsGfmConvertedLink;
    case 'autolink': return labels.warningsGfmConvertedAutolink;
  }
}
