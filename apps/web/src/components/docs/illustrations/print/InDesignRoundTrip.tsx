import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface InDesignRoundTripLabels {
  title: string;
  desc?: string;
  caption?: string;
  indesignTitle: string;
  indesignItems: [string, string, string];
  importArrow: string;
  exportArrow: string;
  postextTitle: string;
  postextItems: [string, string, string];
}

export function InDesignRoundTrip({ labels }: { labels: InDesignRoundTripLabels }) {
  const pink = colorTokens.pink;
  const blue = colorTokens.blue;
  const green = colorTokens.green;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 800 246" maxWidth={800}>
      <defs>
        <DropShadowDef id="idr-shadow" />
        <ArrowMarker id="idr-blue" color={blue.stroke} />
        <ArrowMarker id="idr-green" color={green.stroke} />
      </defs>

      {/* Left: InDesign IDML */}
      <Box x={24} y={28} width={266} height={190} color="pink" rx={8} filter="url(#idr-shadow)" />
      <Label x={157} y={56} anchor="middle" size={12} bold color="pink">{labels.indesignTitle}</Label>
      {labels.indesignItems.map((it, i) => (
        <g key={i}>
          <rect x={44} y={76 + i * 44} width={226} height={34} rx={5} fill="var(--svg-legend-fill)" stroke={pink.stroke} strokeWidth={1.2} />
          <Label x={157} y={97 + i * 44} anchor="middle" size={9.5} color="dark">{it}</Label>
        </g>
      ))}

      {/* Bidirectional arrows */}
      <line x1={296} y1={96} x2={504} y2={96} stroke={blue.stroke} strokeWidth={2.2} markerEnd="url(#idr-blue)" />
      <rect x={324} y={66} width={152} height={24} rx={12} fill={blue.fill} stroke={blue.stroke} strokeWidth={1.2} />
      <Label x={400} y={82} anchor="middle" size={9} mono bold color="blue">{labels.importArrow}</Label>

      <line x1={506} y1={154} x2={298} y2={154} stroke={green.stroke} strokeWidth={2.2} markerEnd="url(#idr-green)" />
      <rect x={324} y={162} width={152} height={24} rx={12} fill={green.fill} stroke={green.stroke} strokeWidth={1.2} />
      <Label x={400} y={178} anchor="middle" size={9} mono bold color="green">{labels.exportArrow}</Label>

      {/* Right: Postext project */}
      <Box x={510} y={28} width={266} height={190} color="blue" rx={8} filter="url(#idr-shadow)" />
      <Label x={643} y={56} anchor="middle" size={12} bold color="blue">{labels.postextTitle}</Label>
      {labels.postextItems.map((it, i) => (
        <g key={i}>
          <rect x={530} y={76 + i * 44} width={226} height={34} rx={5} fill="var(--svg-legend-fill)" stroke={blue.stroke} strokeWidth={1.2} />
          <Label x={643} y={97 + i * 44} anchor="middle" size={9.5} color="dark">{it}</Label>
        </g>
      ))}
    </Figure>
  );
}
