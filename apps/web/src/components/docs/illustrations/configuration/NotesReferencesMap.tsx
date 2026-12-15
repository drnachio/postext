import { getTranslations } from "next-intl/server";
import { Figure } from "../Figure";
import { ArrowMarker, DropShadowDef, Label, colorTokens } from "../primitives";

export interface NotesReferencesMapLabels {
  title: string;
  desc?: string;
  caption?: string;
  pageLabel: string;
  bodyText: string;
  refCall: string;
  footnoteCall: string;
  marginNote: string;
  footnoteBox: string;
  tocIndex: string;
}

export async function NotesReferencesMap({ labels }: { labels: NotesReferencesMapLabels }) {
  const t = await getTranslations("DocsIllustrations");
  const blue = colorTokens.blue;
  const orange = colorTokens.orange;
  const green = colorTokens.green;
  const purple = colorTokens.purple;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 780 296" maxWidth={780}>
      <defs>
        <DropShadowDef id="nrm-shadow" />
        <ArrowMarker id="nrm-blue" color={blue.stroke} />
        <ArrowMarker id="nrm-orange" color={orange.stroke} />
        <ArrowMarker id="nrm-purple" color={purple.stroke} />
      </defs>

      {/* Main page */}
      <rect x={36} y={24} width={452} height={248} rx={6} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" strokeWidth={1.6} filter="url(#nrm-shadow)" />
      <Label x={56} y={46} size={10.5} bold color="dark">{labels.pageLabel}</Label>

      {/* Main text column */}
      <rect x={56} y={58} width={264} height={134} rx={4} fill="none" stroke="var(--svg-legend-stroke)" strokeDasharray="3 3" />
      <Label x={68} y={78} size={9.5} color="mid">{labels.bodyText}</Label>
      <rect x={68} y={90} width={220} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.55} />

      {/* Cross-reference chip */}
      <rect x={68} y={104} width={118} height={20} rx={4} fill={purple.fill} stroke={purple.stroke} strokeWidth={1.2} />
      <Label x={127} y={118} anchor="middle" size={9} mono bold color="purple">{labels.refCall}</Label>

      {/* Margin anchor line */}
      <rect x={68} y={134} width={236} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.55} />

      {/* Footnote marker */}
      <rect x={68} y={150} width={126} height={20} rx={4} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.2} />
      <Label x={131} y={164} anchor="middle" size={9} mono bold color="orange">{labels.footnoteCall}</Label>

      {/* Margin note aligned to calling line */}
      <rect x={338} y={116} width={132} height={56} rx={5} fill={blue.fill} stroke={blue.stroke} strokeWidth={1.5} />
      <Label x={404} y={138} anchor="middle" size={9.5} bold color="blue">{labels.marginNote}</Label>
      <rect x={352} y={148} width={104} height={4} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
      <rect x={352} y={158} width={82} height={4} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
      <line x1={308} y1={136} x2={336} y2={136} stroke={blue.stroke} strokeWidth={1.8} markerEnd="url(#nrm-blue)" />

      {/* Footnote rule + block at bottom of column */}
      <line x1={56} y1={204} x2={148} y2={204} stroke={orange.stroke} strokeWidth={1.5} />
      <rect x={56} y={212} width={264} height={44} rx={5} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.4} />
      <Label x={68} y={232} size={9.5} bold color="orange">{labels.footnoteBox}</Label>
      <rect x={68} y={240} width={224} height={4} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
      <path d="M131 170 V210" fill="none" stroke={orange.stroke} strokeWidth={1.8} markerEnd="url(#nrm-orange)" />

      {/* Right: Auto-numbered TOC / Index / Bibliography target */}
      <rect x={548} y={54} width={196} height={186} rx={8} fill={green.fill} stroke={green.stroke} strokeWidth={1.6} filter="url(#nrm-shadow)" />
      <Label x={646} y={80} anchor="middle" size={11} bold color="green">{labels.tocIndex}</Label>
      {[102, 128, 154, 180, 206].map((y, idx) => (
        <g key={y}>
          <rect x={568} y={y} width={110} height={5} rx={1.5} fill="var(--svg-dark-text)" opacity={0.65} />
          <Label x={724} y={y + 6} anchor="end" size={9} mono bold color="green">{t("pageMark", { page: 12 + idx * 7 })}</Label>
        </g>
      ))}
      <path d="M186 114 H544" fill="none" stroke={purple.stroke} strokeWidth={1.8} strokeDasharray="5 3" markerEnd="url(#nrm-purple)" />
    </Figure>
  );
}
