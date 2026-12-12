// The detail line of the Checks panel's article metadata warning (#1964):
// where in the front matter, what is written there and what is wrong.
import type { WarningPayload } from '../../warnings/types.js';
import type { SandboxLabels } from '../../types/index.js';

type ArticlePayload = Extract<WarningPayload, { kind: 'articleMetadata' }>;

export function articleMetadataDetail(payload: ArticlePayload, labels: SandboxLabels): string {
  const text = {
    orcid: labels.warningsArticleMetadataOrcidDetail,
    doi: labels.warningsArticleMetadataDoiDetail,
    creditRole: labels.warningsArticleMetadataCreditRoleDetail,
    affiliationUndeclared: labels.warningsArticleMetadataAffiliationUndeclaredDetail,
    date: labels.warningsArticleMetadataDateDetail,
    issn: labels.warningsArticleMetadataIssnDetail,
    email: labels.warningsArticleMetadataEmailDetail,
    ror: labels.warningsArticleMetadataRorDetail,
    shape: labels.warningsArticleMetadataShapeDetail,
  }[payload.code] ?? payload.message;
  return `${payload.path}${payload.value ? ` · ${payload.value}` : ''} — ${text}`;
}
