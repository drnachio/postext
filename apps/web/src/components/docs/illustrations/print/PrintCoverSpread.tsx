import { Figure } from "../Figure";
import { DropShadowDef, Label, colorTokens } from "../primitives";

export interface PrintCoverSpreadLabels {
  title: string;
  desc?: string;
  caption?: string;
  bleed: string;
  backFlap: string;
  backCover: string;
  spine: string;
  spineFormula: string;
  frontCover: string;
  frontFlap: string;
  isbn: string;
}

export function PrintCoverSpread({ labels }: { labels: PrintCoverSpreadLabels }) {
  const blue = colorTokens.blue;
  const orange = colorTokens.orange;
  const pink = colorTokens.pink;
  const green = colorTokens.green;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 820 296" maxWidth={820}>
      <defs>
        <DropShadowDef id="pcs-shadow" />
      </defs>

      {/* Outer bleed zone */}
      <rect x={24} y={36} width={772} height={206} rx={4} fill={pink.fill} stroke={pink.stroke} strokeWidth={1.4} strokeDasharray="6 4" />
      <Label x={40} y={24} size={9.5} bold color="pink">{labels.bleed}</Label>

      {/* Trim sheet */}
      <rect x={40} y={52} width={740} height={174} rx={2} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" strokeWidth={1.8} filter="url(#pcs-shadow)" />

      {/* Back flap */}
      <rect x={40} y={52} width={94} height={174} fill={green.fill} stroke={green.stroke} strokeWidth={1.2} />
      <Label x={87} y={142} anchor="middle" size={9.5} bold color="green">{labels.backFlap}</Label>

      {/* Back cover */}
      <rect x={134} y={52} width={240} height={174} fill={blue.fill} stroke={blue.stroke} strokeWidth={1.3} />
      <Label x={254} y={88} anchor="middle" size={11.5} bold color="blue">{labels.backCover}</Label>
      {[106, 118, 130, 142].map((y, idx) => (
        <rect key={y} x={166} y={y} width={idx === 3 ? 120 : 176} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.55} />
      ))}
      {/* ISBN barcode */}
      <rect x={166} y={178} width={72} height={32} rx={3} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" />
      <Label x={202} y={198} anchor="middle" size={8.5} mono bold color="dark">{labels.isbn}</Label>

      {/* Spine */}
      <rect x={374} y={52} width={72} height={174} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.8} />
      <Label x={410} y={136} anchor="middle" size={10.5} bold color="orange">{labels.spine}</Label>
      <Label x={410} y={154} anchor="middle" size={8.5} mono color="orange">{"mm"}</Label>

      {/* Front cover */}
      <rect x={446} y={52} width={240} height={174} fill={blue.fill} stroke={blue.stroke} strokeWidth={1.3} />
      <Label x={566} y={96} anchor="middle" size={12.5} bold color="blue">{labels.frontCover}</Label>
      <rect x={516} y={114} width={100} height={4} rx={2} fill={orange.stroke} />
      <rect x={496} y={134} width={140} height={60} rx={4} fill="var(--svg-legend-fill)" stroke={blue.stroke} opacity={0.8} />

      {/* Front flap */}
      <rect x={686} y={52} width={94} height={174} fill={green.fill} stroke={green.stroke} strokeWidth={1.2} />
      <Label x={733} y={142} anchor="middle" size={9.5} bold color="green">{labels.frontFlap}</Label>

      {/* Fold marks */}
      {[134, 374, 446, 686].map((x) => (
        <g key={x}>
          <line x1={x} y1={32} x2={x} y2={48} stroke="var(--svg-stroke)" strokeWidth={1.5} strokeDasharray="3 2" />
          <line x1={x} y1={230} x2={x} y2={246} stroke="var(--svg-stroke)" strokeWidth={1.5} strokeDasharray="3 2" />
        </g>
      ))}

      {/* Spine width formula callout */}
      <rect x={238} y={254} width={344} height={28} rx={6} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.3} />
      <Label x={410} y={272} anchor="middle" size={9.5} mono bold color="orange">{labels.spineFormula}</Label>
    </Figure>
  );
}
