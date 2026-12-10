import { Figure } from "../Figure";
import { DropShadowDef, Label, colorTokens } from "../primitives";

export interface ComposedSpreadLabels {
  title: string;
  desc?: string;
  caption?: string;
  verso: string;
  recto: string;
  spine: string;
  bleedBand: string;
  innerMargin: string;
  outerMargin: string;
}

export function ComposedSpread({ labels }: { labels: ComposedSpreadLabels }) {
  const blue = colorTokens.blue;
  const pink = colorTokens.pink;
  const orange = colorTokens.orange;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 780 286" maxWidth={780}>
      <defs>
        <DropShadowDef id="cs-shadow" />
      </defs>

      {/* Outer bleed guide */}
      <rect x={52} y={32} width={676} height={212} rx={4} fill="none" stroke={pink.stroke} strokeWidth={1.2} strokeDasharray="5 4" />

      {/* Spread sheet: verso + recto */}
      <rect x={64} y={44} width={652} height={188} rx={2} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" strokeWidth={1.6} filter="url(#cs-shadow)" />

      {/* Full-bleed band crossing the spine */}
      <rect x={52} y={58} width={676} height={42} fill={blue.fill} stroke={blue.stroke} strokeWidth={1.5} />
      <Label x={390} y={84} anchor="middle" size={11} bold color="blue">{labels.bleedBand}</Label>

      {/* Verso content columns */}
      <rect x={96} y={114} width={116} height={94} rx={4} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.2} />
      {[128, 140, 152, 164, 176, 188].map((y) => (
        <rect key={y} x={108} y={y} width={92} height={4.5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.65} />
      ))}
      <rect x={228} y={114} width={126} height={94} rx={4} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" strokeWidth={1.2} />
      {[128, 140, 152, 164, 176, 188].map((y) => (
        <rect key={y} x={240} y={y} width={102} height={4.5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.55} />
      ))}

      {/* Recto content columns */}
      <rect x={426} y={114} width={126} height={94} rx={4} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" strokeWidth={1.2} />
      {[128, 140, 152, 164, 176, 188].map((y) => (
        <rect key={y} x={438} y={y} width={102} height={4.5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.55} />
      ))}
      <rect x={568} y={114} width={116} height={94} rx={4} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.2} />
      <circle cx={626} cy={156} r={22} fill={orange.stroke} opacity={0.4} />
      <rect x={586} y={188} width={80} height={5} rx={1.5} fill={orange.text} opacity={0.75} />

      {/* Center spine crease */}
      <line x1={390} y1={28} x2={390} y2={252} stroke={pink.stroke} strokeWidth={2} strokeDasharray="6 4" />
      <rect x={352} y={248} width={76} height={22} rx={4} fill={pink.fill} stroke={pink.stroke} strokeWidth={1.2} />
      <Label x={390} y={263} anchor="middle" size={9.5} bold color="pink">{labels.spine}</Label>

      {/* Top page labels */}
      <Label x={226} y={22} anchor="middle" size={10.5} bold color="dark">{labels.verso}</Label>
      <Label x={554} y={22} anchor="middle" size={10.5} bold color="dark">{labels.recto}</Label>

      {/* Margin callouts */}
      <Label x={80} y={264} anchor="middle" size={9} color="mid">{labels.outerMargin}</Label>
      <Label x={390} y={20} anchor="middle" size={9} color="pink">{labels.innerMargin}</Label>
      <Label x={700} y={264} anchor="middle" size={9} color="mid">{labels.outerMargin}</Label>
    </Figure>
  );
}
