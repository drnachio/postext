'use client';

// The standards the PDF declares (`pdfGeneration.conformance`, #1962) and
// what an archive copy does and carries (`pdfGeneration.archive`): a PDF/A
// part and level, PDF/UA-1, the answer to a conflict and the attached
// files. Choices that cannot combine are greyed out with the reason.

import {
  PDF_CONFORMANCE_TARGETS,
  pdfAAllowsAttachments,
  pdfATarget,
  pdfConformanceTargets,
  resolvePdfArchiveConfig,
  stripPdfGenerationDefaults,
} from 'postext';
import type { PdfArchiveAttachment, PdfArchiveConfig, PdfConformance, PdfGenerationConfig, PdfXStandard } from 'postext';
import { useSandboxLabels } from '../../../context/SandboxContext.js';
import { FieldGroup, SelectInput, ToggleSwitch } from '../../../controls/index.js';
import type { SandboxLabels } from '../../../types/index.js';

/** Why PDF/A-4 cannot be chosen: PDF/UA-1 is on, or a PDF/X standard is
 *  (both older PDF versions than 2.0); undefined when it can. */
export function pdfA4Blocker(ua: boolean, pdfx: PdfXStandard | undefined): 'ua' | 'pdfx' | undefined {
  if (ua) return 'ua';
  return pdfx && pdfx !== 'none' ? 'pdfx' : undefined;
}

/** `conformance` and `archive` of `raw` replaced by the ones given, both
 *  written through `stripPdfGenerationDefaults` (no empty list, no
 *  default answer); the rest of `raw` as it is. Undefined when nothing is
 *  left. */
export function withConformance(
  raw: PdfGenerationConfig | undefined,
  conformance: PdfConformance[] | undefined,
  archive: PdfArchiveConfig | undefined,
): PdfGenerationConfig | undefined {
  const rest: PdfGenerationConfig = { ...raw };
  delete rest.conformance;
  delete rest.archive;
  const kept = stripPdfGenerationDefaults({ ...(conformance ? { conformance } : {}), ...(archive ? { archive } : {}) });
  const next = { ...rest, ...kept };
  return Object.keys(next).length > 0 ? next : undefined;
}

/** The conformance list for a PDF/A choice (`'none'` or a target) and
 *  PDF/UA-1: the PDF/A target first. */
export function conformanceList(pdfa: string, ua: boolean): PdfConformance[] {
  const t = pdfATarget(pdfa);
  return [...(t ? [t.id] : []), ...(ua ? (['pdfua-1'] as const) : [])];
}

/** `attach` with `kind` added or taken out, in the order the settings
 *  list them. */
export function toggledAttachment(attach: readonly PdfArchiveAttachment[], kind: PdfArchiveAttachment, on: boolean): PdfArchiveAttachment[] {
  return (['source', 'config', 'data'] as const).filter((k) => (k === kind ? on : attach.includes(k)));
}

function targetDescription(id: PdfConformance, labels: SandboxLabels): string {
  switch (id) {
    case 'pdfa-1b': return labels.pdfConformancePdfa1b;
    case 'pdfa-1a': return labels.pdfConformancePdfa1a;
    case 'pdfa-2b': return labels.pdfConformancePdfa2b;
    case 'pdfa-2u': return labels.pdfConformancePdfa2u;
    case 'pdfa-2a': return labels.pdfConformancePdfa2a;
    case 'pdfa-3b': return labels.pdfConformancePdfa3b;
    case 'pdfa-3u': return labels.pdfConformancePdfa3u;
    case 'pdfa-3a': return labels.pdfConformancePdfa3a;
    case 'pdfa-4': return labels.pdfConformancePdfa4;
    default: return labels.pdfConformancePdfa4f;
  }
}

/** `PDF/A-2b`, `PDF/A-4f`: a target as the standard names it. */
function targetName(id: PdfConformance): string {
  return id.replace(/^pdfa-(\d)(\w?)$/, 'PDF/A-$1$2');
}

export interface PdfConformanceFieldsProps {
  raw: PdfGenerationConfig | undefined;
  /** `print.standard`: PDF/A-4 cannot combine with a PDF/X standard. */
  pdfx: PdfXStandard | undefined;
  onChange: (next: PdfGenerationConfig | undefined) => void;
}

export function PdfConformanceFields({ raw, pdfx, onChange }: PdfConformanceFieldsProps) {
  const labels = useSandboxLabels();
  const targets = pdfConformanceTargets(raw?.conformance);
  const pdfa = targets.pdfa?.id ?? 'none';
  const archive = resolvePdfArchiveConfig(raw?.archive);
  const blocker = pdfA4Blocker(targets.pdfua, pdfx);
  const blockedText = blocker === 'ua' ? labels.pdfConformanceA4WithUa : labels.pdfConformanceA4WithPdfX;
  const attachable = pdfAAllowsAttachments(targets.pdfa);
  const uaBlocked = targets.pdfa?.part === 4;

  const setConformance = (list: PdfConformance[]) => onChange(withConformance(raw, list, raw?.archive));
  const setArchive = (next: PdfArchiveConfig) => onChange(withConformance(raw, raw?.conformance, next));

  const pdfaOptions = [
    { value: 'none', label: labels.pdfConformanceNone, description: labels.pdfConformanceNoneDescription },
    ...PDF_CONFORMANCE_TARGETS.filter((id) => id !== 'pdfua-1').map((id) => {
      const blocked = pdfATarget(id)?.part === 4 && blocker !== undefined && id !== pdfa;
      return { value: id, label: targetName(id), description: blocked ? blockedText : targetDescription(id, labels), disabled: blocked };
    }),
  ];
  const attachLabels: Record<PdfArchiveAttachment, string> = {
    source: labels.pdfArchiveAttachSource,
    config: labels.pdfArchiveAttachConfig,
    data: labels.pdfArchiveAttachData,
  };

  return (
    <>
      <FieldGroup title={labels.pdfConformance} description={labels.pdfConformanceDescription}>
        <SelectInput
          label={labels.pdfConformancePdfA}
          value={pdfa}
          options={pdfaOptions}
          onChange={(v) => setConformance(conformanceList(v, targets.pdfua))}
          tooltip={labels.pdfConformancePdfATooltip}
          isDefault={pdfa === 'none'}
          onReset={() => setConformance(conformanceList('none', targets.pdfua))}
        />
        <ToggleSwitch
          label={labels.pdfConformanceUa}
          checked={targets.pdfua}
          onChange={(on) => setConformance(conformanceList(pdfa, on))}
          tooltip={labels.pdfConformanceUaTooltip}
          isDefault={!targets.pdfua}
          onReset={() => setConformance(conformanceList(pdfa, false))}
          disabled={uaBlocked && !targets.pdfua}
          hint={uaBlocked ? labels.pdfConformanceUaWithA4 : undefined}
        />
      </FieldGroup>
      <FieldGroup title={labels.pdfArchive} description={attachable ? labels.pdfArchiveDescription : `${labels.pdfArchiveDescription} ${labels.pdfArchiveAttachHint}`}>
        <SelectInput
          label={labels.pdfArchiveOnConflict}
          value={archive.onConflict}
          options={[
            { value: 'fix', label: labels.pdfArchiveFix },
            { value: 'error', label: labels.pdfArchiveError },
          ]}
          variant="segmented"
          onChange={(v) => setArchive({ ...raw?.archive, onConflict: v === 'error' ? 'error' : 'fix' })}
          tooltip={labels.pdfArchiveOnConflictTooltip}
          isDefault={archive.onConflict === 'fix'}
          onReset={() => setArchive({ ...raw?.archive, onConflict: 'fix' })}
        />
        {(['source', 'config', 'data'] as const).map((kind) => (
          <ToggleSwitch
            key={kind}
            label={attachLabels[kind]}
            checked={archive.attach.includes(kind)}
            onChange={(on) => setArchive({ ...raw?.archive, attach: toggledAttachment(archive.attach, kind, on) })}
            tooltip={labels.pdfArchiveAttachTooltip}
            isDefault={!archive.attach.includes(kind)}
            onReset={() => setArchive({ ...raw?.archive, attach: toggledAttachment(archive.attach, kind, false) })}
            disabled={!attachable && !archive.attach.includes(kind)}
          />
        ))}
      </FieldGroup>
    </>
  );
}
