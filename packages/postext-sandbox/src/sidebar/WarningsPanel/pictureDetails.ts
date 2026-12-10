// The detail lines of the Checks panel's picture warnings: unreadable
// files, SVG fonts and pictures far above print resolution (split out of
// details.ts to keep it under the size limit).
import type { WarningPayload } from '../../warnings/types.js';
import type { SandboxLabels } from '../../types/index.js';
import { localNumber } from '../../viewport/composed/reflowText.js';

type PicturePayload = Extract<WarningPayload, { kind: 'missingImage' | 'svgFontUnavailable' | 'svgFontsTooLarge' | 'pictureOverResolved' }>;

/** A picture warning's detail, `#id` first. */
export function pictureDetail(payload: PicturePayload, labels: SandboxLabels, locale?: string): string {
  switch (payload.kind) {
    case 'missingImage':
      return `#${payload.resourceId} — ${labels.warningsMissingImageDetail}`;
    case 'svgFontUnavailable':
      return `#${payload.resourceId} — ${labels.warningsSvgFontUnavailableDetail.replace('__face__', `${payload.family} ${payload.weight}${payload.style === 'italic' ? ' italic' : ''}`)}`;
    case 'svgFontsTooLarge':
      return `#${payload.resourceId} — ${labels.warningsSvgFontsTooLargeDetail.replace('__size__', String(Math.round(payload.bytes / 1024)))}`;
    case 'pictureOverResolved':
      return `#${payload.resourceId} — ${labels.warningsPictureOverResolvedDetail
        .replace('__ppi__', localNumber(payload.ppi, locale))
        .replace('__target__', localNumber(payload.target, locale))
        .replace('__mp__', localNumber(payload.megapixels, locale))
        .replace('__needed__', localNumber(payload.neededMegapixels, locale))}`;
  }
}
