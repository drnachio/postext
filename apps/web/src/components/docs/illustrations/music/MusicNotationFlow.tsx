import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface MusicNotationFlowLabels {
  title: string;
  desc?: string;
  caption?: string;
  sourceTitle: string;
  sourceFormats: string;
  engraveTitle: string;
  engraveSub: string;
  pageTitle: string;
  pageSub: string;
}

export function MusicNotationFlow({ labels }: { labels: MusicNotationFlowLabels }) {
  const orange = colorTokens.orange;
  const green = colorTokens.green;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 800 248" maxWidth={800}>
      <defs>
        <DropShadowDef id="mnf-shadow" />
        <ArrowMarker id="mnf-arrow" />
      </defs>

      {/* Step 1: Text notation */}
      <Box x={20} y={32} width={220} height={184} color="blue" rx={8} filter="url(#mnf-shadow)" />
      <Label x={130} y={56} anchor="middle" size={11.5} bold color="blue">{labels.sourceTitle}</Label>
      <Label x={130} y={72} anchor="middle" size={9} mono color="mid">{labels.sourceFormats}</Label>
      <rect x={36} y={86} width={188} height={112} rx={5} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" />
      <Label x={46} y={108} size={9} mono bold color="blue">{"```abc"}</Label>
      <Label x={46} y={126} size={9} mono color="dark">{"X:1  M:4/4  K:C"}</Label>
      <Label x={46} y={144} size={9} mono color="dark">{"C D E F | G2 G2 |"}</Label>
      <Label x={46} y={162} size={9} mono color="dark">{"A A A A | G4 |"}</Label>
      <Label x={46} y={180} size={9} mono bold color="blue">{"```"}</Label>

      <line x1={244} y1={124} x2={284} y2={124} stroke="var(--svg-stroke)" strokeWidth={2} markerEnd="url(#mnf-arrow)" />

      {/* Step 2: Engraved vector staff */}
      <Box x={290} y={32} width={230} height={184} color="orange" rx={8} filter="url(#mnf-shadow)" />
      <Label x={405} y={56} anchor="middle" size={11.5} bold color="orange">{labels.engraveTitle}</Label>
      <Label x={405} y={72} anchor="middle" size={9} color="mid">{labels.engraveSub}</Label>

      {/* Drawn 5-line music staff + notes */}
      <rect x={308} y={92} width={194} height={96} rx={5} fill="var(--svg-legend-fill)" stroke={orange.stroke} strokeWidth={1.2} />
      {[114, 124, 134, 144, 154].map((y) => (
        <line key={y} x1={320} y1={y} x2={490} y2={y} stroke="var(--svg-stroke)" strokeWidth={1.1} />
      ))}
      {/* Barlines */}
      <line x1={408} y1={114} x2={408} y2={154} stroke="var(--svg-stroke)" strokeWidth={1.4} />
      <line x1={488} y1={114} x2={488} y2={154} stroke="var(--svg-stroke)" strokeWidth={2.2} />
      {/* Noteheads + stems */}
      {[
        [342, 154],
        [364, 149],
        [386, 144],
        [428, 134],
        [458, 124],
      ].map(([cx, cy], idx) => (
        <g key={idx}>
          <ellipse cx={cx} cy={cy} rx={5.5} ry={4} fill={orange.stroke} transform={`rotate(-18 ${cx} ${cy})`} />
          <line x1={cx! + 4.8} y1={cy} x2={cx! + 4.8} y2={cy! - 24} stroke={orange.stroke} strokeWidth={1.6} />
        </g>
      ))}
      {/* Beam */}
      <line x1={347} y1={130} x2={391} y2={120} stroke={orange.stroke} strokeWidth={3.2} />

      <line x1={524} y1={124} x2={564} y2={124} stroke="var(--svg-stroke)" strokeWidth={2} markerEnd="url(#mnf-arrow)" />

      {/* Step 3: Composed page */}
      <Box x={570} y={32} width={210} height={184} color="green" rx={8} filter="url(#mnf-shadow)" />
      <Label x={675} y={56} anchor="middle" size={11.5} bold color="green">{labels.pageTitle}</Label>
      <Label x={675} y={72} anchor="middle" size={9} color="mid">{labels.pageSub}</Label>
      <rect x={596} y={88} width={158} height={112} rx={4} fill="var(--svg-legend-fill)" stroke={green.stroke} strokeWidth={1.3} />
      <rect x={608} y={98} width={134} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
      <rect x={608} y={108} width={118} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
      {/* Mini staff embedded cleanly in prose */}
      <rect x={608} y={120} width={134} height={36} rx={3} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.1} />
      {[130, 136, 142, 148].map((y) => (
        <line key={y} x1={616} y1={y} x2={734} y2={y} stroke={orange.stroke} strokeWidth={0.9} opacity={0.8} />
      ))}
      <rect x={608} y={166} width={134} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
      <rect x={608} y={176} width={96} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
    </Figure>
  );
}
