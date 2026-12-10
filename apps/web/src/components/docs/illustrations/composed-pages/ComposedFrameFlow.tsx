import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface ComposedFrameFlowLabels {
  title: string;
  desc?: string;
  caption?: string;
  chainTitle: string;
  chainSub: string;
  frameA: string;
  frameB: string;
  repeatTitle: string;
  repeatSub: string;
  cardLabel: string;
  ladderTitle: string;
  ladderSub: string;
  ladderSteps: [string, string, string];
}

export function ComposedFrameFlow({ labels }: { labels: ComposedFrameFlowLabels }) {
  const blue = colorTokens.blue;
  const green = colorTokens.green;
  const orange = colorTokens.orange;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 820 278" maxWidth={820}>
      <defs>
        <DropShadowDef id="cff-shadow" />
        <ArrowMarker id="cff-arrow-blue" color={blue.stroke} />
        <ArrowMarker id="cff-arrow-orange" color={orange.stroke} />
      </defs>

      {/* Panel 1: Chained frames (next) */}
      <Box x={18} y={20} width={250} height={238} color="blue" rx={8} filter="url(#cff-shadow)" />
      <Label x={143} y={44} anchor="middle" size={11.5} bold color="blue">{labels.chainTitle}</Label>
      <Label x={143} y={60} anchor="middle" size={9} mono color="mid">{labels.chainSub}</Label>

      <rect x={36} y={76} width={94} height={154} rx={5} fill="var(--svg-legend-fill)" stroke={blue.stroke} strokeWidth={1.5} />
      <Label x={83} y={94} anchor="middle" size={9} mono bold color="blue">{labels.frameA}</Label>
      {[106, 118, 130, 142, 154, 166, 178, 190, 202, 214].map((y) => (
        <rect key={y} x={46} y={y} width={74} height={4.5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.65} />
      ))}

      <rect x={156} y={76} width={94} height={154} rx={5} fill="var(--svg-legend-fill)" stroke={blue.stroke} strokeWidth={1.5} />
      <Label x={203} y={94} anchor="middle" size={9} mono bold color="blue">{labels.frameB}</Label>
      {[106, 118, 130, 142, 154].map((y, idx) => (
        <rect key={y} x={166} y={y} width={idx === 4 ? 46 : 74} height={4.5} rx={1.5} fill={blue.stroke} opacity={0.85} />
      ))}

      <path d="M124 216 C144 216 140 108 154 108" fill="none" stroke={blue.stroke} strokeWidth={2} markerEnd="url(#cff-arrow-blue)" />

      {/* Panel 2: Repeated slots / card grid */}
      <Box x={285} y={20} width={250} height={238} color="green" rx={8} filter="url(#cff-shadow)" />
      <Label x={410} y={44} anchor="middle" size={11.5} bold color="green">{labels.repeatTitle}</Label>
      <Label x={410} y={60} anchor="middle" size={9} mono color="mid">{labels.repeatSub}</Label>

      {[
        [305, 78, "1"],
        [415, 78, "2"],
        [305, 162, "3"],
        [415, 162, "4"],
      ].map(([x, y, num]) => (
        <g key={String(num)}>
          <rect x={Number(x)} y={Number(y)} width={100} height={72} rx={5} fill="var(--svg-legend-fill)" stroke={green.stroke} strokeWidth={1.5} />
          <Label x={Number(x) + 10} y={Number(y) + 18} size={9} bold color="green">{`${labels.cardLabel} ${num}`}</Label>
          <rect x={Number(x) + 10} y={Number(y) + 28} width={78} height={4.5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
          <rect x={Number(x) + 10} y={Number(y) + 39} width={66} height={4.5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
          <rect x={Number(x) + 10} y={Number(y) + 50} width={52} height={4.5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
        </g>
      ))}

      {/* Panel 3: Overflow reflow ladder */}
      <Box x={552} y={20} width={250} height={238} color="orange" rx={8} filter="url(#cff-shadow)" />
      <Label x={677} y={44} anchor="middle" size={11.5} bold color="orange">{labels.ladderTitle}</Label>
      <Label x={677} y={60} anchor="middle" size={9} color="mid">{labels.ladderSub}</Label>

      {labels.ladderSteps.map((step, i) => {
        const y = 82 + i * 54;
        return (
          <g key={i}>
            <rect x={572} y={y} width={210} height={38} rx={5} fill="var(--svg-legend-fill)" stroke={orange.stroke} strokeWidth={1.5} />
            <circle cx={592} cy={y + 19} r={10} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.2} />
            <Label x={592} y={y + 23} anchor="middle" size={9.5} bold color="orange">{i + 1}</Label>
            <Label x={610} y={y + 23} size={9.5} color="dark">{step}</Label>
            {i < 2 && (
              <line x1={677} y1={y + 38} x2={677} y2={y + 52} stroke={orange.stroke} strokeWidth={1.6} markerEnd="url(#cff-arrow-orange)" />
            )}
          </g>
        );
      })}
    </Figure>
  );
}
