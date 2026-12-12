// The detail line of the Checks panel's article metadata warning (#1964):
// where in the front matter, what is written there and what is wrong; and
// of a JATS writer's or checks' warning (#2006).
import type { WarningPayload } from '../../warnings/types.js';
import type { SandboxLabels } from '../../types/index.js';

type ArticlePayload = Extract<WarningPayload, { kind: 'articleMetadata' }>;
type JatsPayload = Extract<WarningPayload, { kind: 'jatsCheck' }>;

const JATS_GROUP_LABELS: Record<JatsPayload['group'], keyof SandboxLabels> = {
  structure: 'projectJatsGroupStructure',
  metadata: 'projectJatsGroupMetadata',
  pmc: 'projectJatsGroupPmc',
  scielo: 'projectJatsGroupScielo',
  figures: 'projectJatsGroupFigures',
  references: 'projectJatsGroupReferences',
  math: 'projectJatsGroupMath',
};

/** A JATS warning's detail (#2006): the export dialog's group and where
 *  in the XML or the front matter. */
export function jatsCheckDetail(payload: JatsPayload, labels: SandboxLabels): string {
  return `${labels[JATS_GROUP_LABELS[payload.group]]}${payload.path ? ` · ${payload.path}` : ''}`;
}

/** The detail of either article warning. */
export function articleDetail(payload: ArticlePayload | JatsPayload, labels: SandboxLabels): string {
  return payload.kind === 'jatsCheck' ? jatsCheckDetail(payload, labels) : articleMetadataDetail(payload, labels);
}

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
