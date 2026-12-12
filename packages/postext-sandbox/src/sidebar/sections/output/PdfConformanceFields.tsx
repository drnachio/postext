'use client';

// The standards the PDF declares (`pdfGeneration.conformance`, #1962) and
// what an archive copy does and carries (`pdfGeneration.archive`): a PDF/A
// part and level, PDF/UA-1 or PDF/UA-2 (#1995) and where its formulas'
// MathML goes (#1976), the answer to a conflict and the attached files.
// Choices that cannot combine are greyed out with the reason.

import {
  PDF_CONFORMANCE_TARGETS,
  pdfAAllowsAttachments,
  pdfATarget,
  pdfConformanceTargets,
  resolvePdfArchiveConfig,
  stripPdfGenerationDefaults,
} from 'postext';
import type { PdfArchiveAttachment, PdfArchiveConfig, PdfConformance, PdfFormulaMathML, PdfGenerationConfig, PdfXStandard } from 'postext';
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

/** The conformance list for a PDF/A choice (`'none'` or a target) and a
 *  PDF/UA part (`true` is part 1; `false` none): the PDF/A target first. */
export function conformanceList(pdfa: string, ua: boolean | 1 | 2): PdfConformance[] {
  const t = pdfATarget(pdfa);
  const part = ua === true ? 1 : ua;
  return [...(t ? [t.id] : []), ...(part ? ([`pdfua-${part}`] as const) : [])];
}

/** Why PDF/UA-2 cannot be chosen: a PDF/A part before 4, or a PDF/X
 *  standard (older PDF versions than 2.0); undefined when it can. */
export function pdfUa2Blocker(pdfaPart: number | undefined, pdfx: PdfXStandard | undefined): 'pdfa' | 'pdfx' | undefined {
  if (pdfaPart !== undefined && pdfaPart < 4) return 'pdfa';
  return pdfx && pdfx !== 'none' ? 'pdfx' : undefined;
}

/** `raw` with `formulaMathML` set (`'auto'`, the default, is left out).
 *  Undefined when nothing is left. */
export function withFormulaMathML(raw: PdfGenerationConfig | undefined, mode: PdfFormulaMathML): PdfGenerationConfig | undefined {
  const next: PdfGenerationConfig = { ...raw };
  if (mode === 'auto') delete next.formulaMathML;
  else next.formulaMathML = mode;
  return Object.keys(next).length > 0 ? next : undefined;
}

/** The choices of `formulaMathML`: without PDF/UA-2 the two that write
 *  MathML are greyed out with the reason (the one set stays choosable). */
export function formulaMathMLOptions(labels: SandboxLabels, blocked: boolean, current: string) {
  const writes = (value: PdfFormulaMathML, label: string, description: string) => {
    const off = blocked && value !== current;
    return { value, label, description: blocked ? labels.pdfFormulaMathMLNeedsUa2 : description, disabled: off };
  };
  return [
    { value: 'auto', label: labels.pdfFormulaMathMLAuto, description: labels.pdfFormulaMathMLAutoDescription },
    writes('associated', labels.pdfFormulaMathMLAssociated, labels.pdfFormulaMathMLAssociatedDescription),
    writes('structure', labels.pdfFormulaMathMLStructure, labels.pdfFormulaMathMLStructureDescription),
    { value: 'none', label: labels.pdfFormulaMathMLNone, description: labels.pdfFormulaMathMLNoneDescription },
  ];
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
  const ua1 = targets.pdfua && !targets.pdfua2;
  const ua2 = !!targets.pdfua2;
  const blocker = pdfA4Blocker(ua1, pdfx);
  const blockedText = blocker === 'ua' ? labels.pdfConformanceA4WithUa : labels.pdfConformanceA4WithPdfX;
  const attachable = pdfAAllowsAttachments(targets.pdfa);
  const uaBlocked = targets.pdfa?.part === 4;
  const ua2Blocked = pdfUa2Blocker(targets.pdfa?.part, pdfx) !== undefined;
  const formulaMathML = raw?.formulaMathML ?? 'auto';
  // Only a PDF/UA-2 file carries MathML (#1976).
  const mathmlBlocked = !ua2 || ua2Blocked;

  const setConformance = (list: PdfConformance[]) => onChange(withConformance(raw, list, raw?.archive));
  const setArchive = (next: PdfArchiveConfig) => onChange(withConformance(raw, raw?.conformance, next));

  const pdfaOptions = [
    { value: 'none', label: labels.pdfConformanceNone, description: labels.pdfConformanceNoneDescription },
    ...PDF_CONFORMANCE_TARGETS.filter((id) => id !== 'pdfua-1' && id !== 'pdfua-2').map((id) => {
      const part = pdfATarget(id)?.part ?? 0;
      const blocked = part === 4 && blocker !== undefined && id !== pdfa;
      // PDF/UA-2 is PDF 2.0: parts 1 to 3 are older.
      const blockedByUa2 = part < 4 && ua2 && id !== pdfa;
      return {
        value: id,
        label: targetName(id),
        description: blocked ? blockedText : blockedByUa2 ? labels.pdfConformanceWithUa2 : targetDescription(id, labels),
        disabled: blocked || blockedByUa2,
      };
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
          onChange={(v) => setConformance(conformanceList(v, ua2 ? 2 : ua1))}
          tooltip={labels.pdfConformancePdfATooltip}
          isDefault={pdfa === 'none'}
          onReset={() => setConformance(conformanceList('none', ua2 ? 2 : ua1))}
        />
        <ToggleSwitch
          label={labels.pdfConformanceUa}
          checked={ua1}
          onChange={(on) => setConformance(conformanceList(pdfa, on ? 1 : false))}
          tooltip={labels.pdfConformanceUaTooltip}
          isDefault={!ua1}
          onReset={() => setConformance(conformanceList(pdfa, ua2 ? 2 : false))}
          disabled={uaBlocked && !ua1}
          hint={uaBlocked ? labels.pdfConformanceUaWithA4 : undefined}
        />
        <ToggleSwitch
          label={labels.pdfConformanceUa2}
          checked={ua2}
          onChange={(on) => setConformance(conformanceList(pdfa, on ? 2 : false))}
          tooltip={labels.pdfConformanceUa2Tooltip}
          isDefault={!ua2}
          onReset={() => setConformance(conformanceList(pdfa, ua1))}
          disabled={ua2Blocked && !ua2}
          hint={ua2Blocked ? labels.pdfConformanceUa2Needs20 : undefined}
        />
        <SelectInput
          label={labels.pdfFormulaMathML}
          value={formulaMathML}
          options={formulaMathMLOptions(labels, mathmlBlocked, formulaMathML)}
          onChange={(v) => onChange(withFormulaMathML(raw, v as PdfFormulaMathML))}
          tooltip={labels.pdfFormulaMathMLTooltip}
          isDefault={formulaMathML === 'auto'}
          onReset={() => onChange(withFormulaMathML(raw, 'auto'))}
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
