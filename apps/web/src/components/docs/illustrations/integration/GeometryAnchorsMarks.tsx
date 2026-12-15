import { getTranslations } from "next-intl/server";
import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface GeometryAnchorsMarksLabels {
  title: string;
  desc?: string;
  caption?: string;
  sourceTitle: string;
  anchorLabel: string;
  pageTitle: string;
  hitTestLabel: string;
  markLayerLabel: string;
}

export async function GeometryAnchorsMarks({ labels }: { labels: GeometryAnchorsMarksLabels }) {
  const t = await getTranslations("DocsIllustrations");
  const blue = colorTokens.blue;
  const orange = colorTokens.orange;
  const green = colorTokens.green;
  const purple = colorTokens.purple;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 800 256" maxWidth={800}>
      <defs>
        <DropShadowDef id="gam-shadow" />
        <ArrowMarker id="gam-blue" color={blue.stroke} />
        <ArrowMarker id="gam-orange" color={orange.stroke} />
      </defs>

      {/* Left: Source offsets & anchors */}
      <Box x={24} y={24} width={264} height={208} color="blue" rx={8} filter="url(#gam-shadow)" />
      <Label x={156} y={50} anchor="middle" size={11.5} bold color="blue">{labels.sourceTitle}</Label>
      <rect x={42} y={66} width={228} height={144} rx={5} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" />
      <Label x={54} y={90} size={9} mono color="mid">{`00: # ${t("marksChapter")}`}</Label>
      <rect x={50} y={102} width={212} height={26} rx={4} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.3} />
      <Label x={58} y={119} size={9} mono bold color="orange">{`24..68  ${t("marksHighlighted")}`}</Label>
      <Label x={54} y={150} size={9} mono color="mid">{`70: ${t("marksNextParagraph")}`}</Label>
      <rect x={54} y={170} width={204} height={24} rx={4} fill={purple.fill} stroke={purple.stroke} strokeWidth={1.1} />
      <Label x={156} y={186} anchor="middle" size={8.8} mono bold color="purple">{labels.anchorLabel}</Label>

      {/* Mapping arrows */}
      <line x1={294} y1={115} x2={446} y2={115} stroke={orange.stroke} strokeWidth={2} markerEnd="url(#gam-orange)" />
      <line x1={446} y1={164} x2={294} y2={164} stroke={blue.stroke} strokeWidth={2} strokeDasharray="5 3" markerEnd="url(#gam-blue)" />
      <Label x={370} y={104} anchor="middle" size={9} bold color="orange">{labels.markLayerLabel}</Label>
      <Label x={370} y={182} anchor="middle" size={9} bold color="blue">{labels.hitTestLabel}</Label>

      {/* Right: Rendered page geometry with rects & highlight overlay */}
      <Box x={452} y={24} width={324} height={208} color="green" rx={8} filter="url(#gam-shadow)" />
      <Label x={614} y={50} anchor="middle" size={11.5} bold color="green">{labels.pageTitle}</Label>

      <rect x={478} y={66} width={272} height={144} rx={5} fill="var(--svg-legend-fill)" stroke={green.stroke} strokeWidth={1.4} />
      <rect x={496} y={82} width={140} height={8} rx={2} fill="var(--svg-dark-text)" opacity={0.75} />
      {/* Highlighted rect */}
      <rect x={496} y={102} width={236} height={22} rx={3} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.6} />
      <rect x={504} y={110} width={218} height={5} rx={1.5} fill={orange.text} opacity={0.85} />
      {/* Coordinates badge */}
      <Label x={496} y={142} size={8.5} mono color="green">{"rect: { x: 42, y: 118, w: 310, h: 16 }"}</Label>
      {/* Pointer hit-test crosshair */}
      <circle cx={612} cy={166} r={8} fill={blue.fill} stroke={blue.stroke} strokeWidth={1.5} />
      <line x1={600} y1={166} x2={624} y2={166} stroke={blue.stroke} strokeWidth={1.2} />
      <line x1={612} y1={154} x2={612} y2={178} stroke={blue.stroke} strokeWidth={1.2} />
      <Label x={632} y={170} size={8.8} mono bold color="blue">{"hitTest(x, y)"}</Label>
    </Figure>
  );
}
