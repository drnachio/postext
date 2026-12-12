// The title and detail lines of the Checks panel's PDF/A and PDF/UA
// warnings (#1962): a `pdfGeneration.conformance` no file can meet, and
// what the last PDF written changed or left out for its targets.
import type { WarningPayload } from '../../warnings/types.js';
import type { SandboxLabels } from '../../types/index.js';

type ConflictPayload = Extract<WarningPayload, { kind: 'pdfConformanceConflict' }>;
type ArchivePayload = Extract<WarningPayload, { kind: 'pdfArchive' }>;

/** The title of a warning about the last PDF written. */
export function pdfArchiveTitle(payload: ArchivePayload, labels: SandboxLabels): string {
  return {
    formScript: labels.warningsPdfaFormScriptTitle,
    attachmentSkipped: labels.warningsPdfaAttachmentSkippedTitle,
    attachmentMissing: labels.warningsPdfaAttachmentMissingTitle,
    placedPdf: labels.warningsPdfaPlacedPdfTitle,
    transparency: labels.warningsPdfaTransparencyTitle,
  }[payload.problem];
}

/** The text of a combination no file meets, by the engine's problem word
 *  (an unknown word reads as a target that names no standard). */
function conflictText(payload: ConflictPayload, labels: SandboxLabels): string {
  switch (payload.suggestion) {
    case 'twoPdfA': return labels.warningsPdfConformanceTwoPdfADetail;
    case 'pdfA4WithUa1': return labels.warningsPdfConformanceA4WithUaDetail;
    case 'pdfA4WithPdfX': return labels.warningsPdfConformanceA4WithPdfXDetail;
    case 'twoPdfUa': return labels.warningsPdfConformanceTwoUaDetail;
    case 'pdfUa2WithEarlierPdfA': return labels.warningsPdfConformanceUa2WithEarlierPdfADetail;
    case 'pdfUa2WithPdfX': return labels.warningsPdfConformanceUa2WithPdfXDetail;
    case 'untagged': return labels.warningsPdfConformanceUntaggedDetail;
    case 'attachNotAllowed': return labels.warningsPdfConformanceAttachDetail;
    case 'mathmlWithoutUa2': return labels.warningsPdfConformanceMathmlWithoutUa2Detail;
    case 'mathmlFileWithPdfA4': return labels.warningsPdfConformanceMathmlFileWithPdfA4Detail;
    default: return labels.warningsPdfConformanceUnknownDetail;
  }
}

export function conformanceDetail(payload: ConflictPayload | ArchivePayload, labels: SandboxLabels): string {
  if (payload.kind === 'pdfConformanceConflict') {
    return `${payload.path} — ${conflictText(payload, labels).replaceAll('__value__', payload.value)}`;
  }
  const text = {
    formScript: labels.warningsPdfaFormScriptDetail,
    attachmentSkipped: labels.warningsPdfaAttachmentSkippedDetail,
    attachmentMissing: labels.warningsPdfaAttachmentMissingDetail,
    placedPdf: labels.warningsPdfaPlacedPdfDetail,
    transparency: labels.warningsPdfaTransparencyDetail,
  }[payload.problem]
    .replaceAll('__value__', payload.value ?? '')
    .replaceAll('__count__', String(payload.count ?? 0));
  return payload.stale ? `${text} ${labels.warningsPdfFontStale}` : text;
}
