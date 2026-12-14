// The detail lines of the Checks panel's diagram (#1958) and accessible-maths
// (#1959) warnings, apart from details.ts to keep it under the size limit.
import { DIAGRAM_FORMAT_NAMES } from 'postext';
import type { WarningPayload } from '../../warnings/types.js';
import type { SandboxLabels } from '../../types/index.js';

type DiagramPayload = Extract<WarningPayload, { kind: 'diagram' }>;
type MathPayload = Extract<WarningPayload, { kind: 'math' }>;

/** A diagram warning's detail, `#id` first. */
export function diagramDetail(payload: DiagramPayload, labels: SandboxLabels): string {
  // A fence in Graphviz DOT, D2 or PlantUML names its own language (#1969).
  const other = payload.format !== undefined;
  const text = {
    syntaxError: other
      ? (payload.line !== undefined ? labels.warningsDiagramSyntaxLineFormatDetail : labels.warningsDiagramSyntaxFormatDetail)
      : (payload.line !== undefined ? labels.warningsDiagramSyntaxLineDetail : labels.warningsDiagramSyntaxDetail),
    typeUnsupported: other ? labels.warningsDiagramTypeFormatDetail : labels.warningsDiagramTypeDetail,
    styleIgnored: other ? labels.warningsDiagramLookFormatDetail : labels.warningsDiagramStyleDetail,
    unknownClass: labels.warningsDiagramClassDetail,
    unknownTheme: labels.warningsDiagramThemeDetail,
    chartDataMissing: labels.warningsDiagramDataDetail,
    scaled: labels.warningsDiagramScaledDetail,
    hairline: labels.warningsDiagramHairlineDetail,
    textTooSmall: labels.warningsDiagramTextDetail,
    staleHint: labels.warningsDiagramStaleHintDetail,
  }[payload.problem];
  return `#${payload.resourceId} — ${text
    .replace('__name__', payload.name ?? '')
    .replace('__format__', payload.format ? DIAGRAM_FORMAT_NAMES[payload.format] : '')
    .replace('__line__', String(payload.line ?? ''))
    .replace('__scale__', String(Math.round((payload.scale ?? 1) * 100)))
    .replace('__pt__', String(payload.sizePt ?? 0))}`;
}

/** How much of a formula's TeX the detail quotes. */
const QUOTED_TEX = 60;

/** A `math` warning's detail: the formula quoted, what it names. */
export function mathDetail(payload: MathPayload, labels: SandboxLabels): string {
  const tex = payload.text ?? '';
  const quoted = tex.length > QUOTED_TEX ? `${tex.slice(0, QUOTED_TEX - 1)}…` : tex;
  const text = {
    macroUnknown: labels.warningsMathMacroDetail,
    mathmlUnsupported: labels.warningsMathMathmlDetail,
    speechUnavailable: labels.warningsMathSpeechDetail,
    speechFallback: labels.warningsMathSpeechFallbackDetail,
    mathmlInvalid: labels.warningsMathMathmlInvalidDetail,
    mathmlContentOnly: labels.warningsMathMathmlContentDetail,
    mathmlElement: labels.warningsMathMathmlElementDetail,
  }[payload.problem];
  return text.replace('__tex__', quoted).replace('__name__', payload.name ?? '');
}
