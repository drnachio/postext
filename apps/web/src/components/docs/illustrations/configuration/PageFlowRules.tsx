import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface PageFlowRulesLabels {
  title: string;
  desc?: string;
  caption?: string;
  beforeTitle: string;
  afterTitle: string;
  widowBadge: string;
  orphanBadge: string;
  unbalancedBadge: string;
  balancedBadge: string;
  keepBadge: string;
}

export function PageFlowRules({ labels }: { labels: PageFlowRulesLabels }) {
  const pink = colorTokens.pink;
  const green = colorTokens.green;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 800 286" maxWidth={800}>
      <defs>
        <DropShadowDef id="pfr-shadow" />
        <ArrowMarker id="pfr-arrow" />
      </defs>

      {/* Left: Without page-flow rules */}
      <Box x={20} y={20} width={344} height={246} color="pink" rx={8} filter="url(#pfr-shadow)" />
      <Label x={192} y={44} anchor="middle" size={11.5} bold color="pink">{labels.beforeTitle}</Label>

      {/* Col 1 */}
      <rect x={40} y={58} width={144} height={164} rx={4} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" />
      {[70, 82, 94, 106, 118, 130, 142, 154, 166].map((y) => (
        <rect key={y} x={50} y={y} width={124} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.55} />
      ))}
      {/* Lonely heading + orphan at bottom */}
      <rect x={50} y={188} width={88} height={7} rx={2} fill={pink.stroke} />
      <rect x={50} y={202} width={124} height={5} rx={1.5} fill={pink.stroke} opacity={0.8} />
      <Label x={112} y={242} anchor="middle" size={9} bold color="pink">{labels.orphanBadge}</Label>

      {/* Col 2 */}
      <rect x={200} y={58} width={144} height={164} rx={4} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" />
      {/* Widow line at top */}
      <rect x={210} y={70} width={72} height={5} rx={1.5} fill={pink.stroke} />
      {[92, 104, 116].map((y) => (
        <rect key={y} x={210} y={y} width={124} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.55} />
      ))}
      <Label x={272} y={242} anchor="middle" size={9} bold color="pink">{`${labels.widowBadge} · ${labels.unbalancedBadge}`}</Label>

      {/* Arrow */}
      <line x1={374} y1={144} x2={424} y2={144} stroke="var(--svg-stroke)" strokeWidth={2.2} markerEnd="url(#pfr-arrow)" />

      {/* Right: With Postext page-flow rules */}
      <Box x={436} y={20} width={344} height={246} color="green" rx={8} filter="url(#pfr-shadow)" />
      <Label x={608} y={44} anchor="middle" size={11.5} bold color="green">{labels.afterTitle}</Label>

      {/* Col 1 balanced */}
      <rect x={456} y={58} width={144} height={164} rx={4} fill="var(--svg-legend-fill)" stroke={green.stroke} strokeWidth={1.2} />
      {[70, 82, 94, 106, 118, 130, 142, 154, 166, 178].map((y) => (
        <rect key={y} x={466} y={y} width={124} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.65} />
      ))}
      <Label x={528} y={242} anchor="middle" size={9} bold color="green">{labels.balancedBadge}</Label>

      {/* Col 2 balanced with heading kept with paragraph */}
      <rect x={616} y={58} width={144} height={164} rx={4} fill="var(--svg-legend-fill)" stroke={green.stroke} strokeWidth={1.2} />
      <rect x={626} y={70} width={92} height={7} rx={2} fill={green.stroke} />
      {[84, 96, 108, 120, 132, 144, 156, 168, 180].map((y) => (
        <rect key={y} x={626} y={y} width={124} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.65} />
      ))}
      <Label x={688} y={242} anchor="middle" size={9} bold color="green">{labels.keepBadge}</Label>
    </Figure>
  );
}
