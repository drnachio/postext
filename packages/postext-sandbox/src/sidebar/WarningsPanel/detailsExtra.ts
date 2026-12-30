'use client';

import type { WarningPayload } from '../../warnings/types.js';
import type { EngineNotice } from '../../book/engineNotices.js';
import type { ComposedExtraWarningPayload, EngineWarningPayload } from '../../warnings/types/extra.js';
import type { SandboxLabels } from '../../types/index.js';

export type ExtraDetailPayload = ComposedExtraWarningPayload | EngineWarningPayload | Extract<WarningPayload, { kind: 'folioMissing' }>;

const EXTRA_KINDS = new Set<string>([
  'duplicatePageId', 'duplicatePageLabel', 'pageLabelOutOfSequence',
  'overlayOutsideComposedPage', 'overlayFrameUnknown', 'overlayRegionMissing',
  'overlayRegionOutOfBounds', 'overlayRegionOverlap', 'decorationPairOverlap', 'imageSliceClamped', 'folioMissing', 'engineFallback',
]);

export function isExtraDetailPayload(payload: WarningPayload): payload is ExtraDetailPayload {
  return EXTRA_KINDS.has(payload.kind);
}

function engineDetail(payload: Omit<EngineWarningPayload, 'kind'>, labels: SandboxLabels): string {
  const text = {
    session: labels.warningsEngineUnavailableDetail,
    chapter: labels.warningsEngineFallbackChapterDetail,
    book: labels.warningsEngineFallbackBookDetail,
    cover: labels.warningsEngineFallbackCoverDetail,
    edition: labels.warningsEngineFallbackEditionDetail,
  }[payload.part];
  return text.replace('__locale__', () => payload.locale ?? '').replace('__reason__', () => payload.reason);
}

/** A notice of the layout engine (#2805) for a list outside the panel. */
export const engineNoticeText = (notice: EngineNotice, labels: SandboxLabels): string =>
  `${notice.title ? `${notice.title}: ` : ''}${engineDetail(notice, labels)}`;

/** Detail text for composed-page identity (#2287), overlay exercises (#2291),
 *  missing-folio and layout engine (#2805) warnings. */
export function composedExtraDetail(payload: ExtraDetailPayload, labels: SandboxLabels): string {
  switch (payload.kind) {
    case 'duplicatePageId':
      return labels.warningsDuplicatePageIdDetail.replace('__id__', payload.id).replace('__first__', String(payload.firstPage)).replace('__page__', String(payload.page));
    case 'duplicatePageLabel':
      return labels.warningsDuplicatePageLabelDetail.replace('__label__', payload.label).replace('__first__', String(payload.firstPage)).replace('__page__', String(payload.page));
    case 'pageLabelOutOfSequence':
      return labels.warningsPageLabelOutOfSequenceDetail.replace('__label__', payload.label).replace('__prev__', payload.previousLabel).replace('__expected__', payload.expectedLabel).replace('__page__', String(payload.page));
    case 'overlayOutsideComposedPage':
      return labels.warningsOverlayOutsideComposedPageDetail;
    case 'overlayFrameUnknown':
      return labels.warningsOverlayFrameUnknownDetail.replace('__frame__', payload.frame).replace('__template__', payload.template).replace('__page__', String(payload.page));
    case 'overlayRegionMissing':
      return labels.warningsOverlayRegionMissingDetail.replace('__page__', String(payload.page));
    case 'overlayRegionOutOfBounds':
      return labels.warningsOverlayRegionOutOfBoundsDetail.replace('__page__', String(payload.page));
    case 'overlayRegionOverlap':
      return labels.warningsOverlayRegionOverlapDetail.replace('__page__', String(payload.page));
    case 'decorationPairOverlap':
      return labels.warningsDecorationPairOverlapDetail
        .replace('__element__', payload.element)
        .replace('__with__', payload.withElement)
        .replace('__area__', String(payload.overlapMm2))
        .replace('__dir__', payload.direction)
        .replace('__pt__', String(payload.displacementPt))
        .replace('__mm__', String(payload.displacementMm))
        .replace('__page__', String(payload.page));
    case 'imageSliceClamped':
      return labels.warningsImageSliceClampedDetail
        .replace('__element__', payload.element)
        .replace('__resource__', payload.resourceId)
        .replace('__insets__', String(payload.insetsMm))
        .replace('__available__', String(payload.availableMm))
        .replace('__page__', String(payload.page));
    case 'engineFallback':
      return engineDetail(payload, labels);
    case 'folioMissing':
      return `${payload.elementId} (${payload.slot}) — ${labels.warningsFolioMissingDetail
        .replace('__page__', String(payload.page)).replace('__template__', payload.template)
        .replace('__drawn__', String(payload.drawnOn))
        .replace('__siblings__', String(payload.siblings))}`;
  }
}
