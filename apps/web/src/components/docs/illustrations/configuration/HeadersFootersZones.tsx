import { Figure } from "../Figure";
import { DropShadowDef, Label, colorTokens } from "../primitives";

export interface HeadersFootersZonesLabels {
  title: string;
  desc?: string;
  caption?: string;
  evenPage: string;
  oddPage: string;
  headerZone: string;
  footerZone: string;
  bookTitle: string;
  chapterTitle: string;
  leftFolio: string;
  rightFolio: string;
  bodyArea: string;
}

export function HeadersFootersZones({ labels }: { labels: HeadersFootersZonesLabels }) {
  const blue = colorTokens.blue;
  const orange = colorTokens.orange;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 780 300" maxWidth={780}>
      <defs>
        <DropShadowDef id="hfz-shadow" />
      </defs>

      {/* Even (left) page */}
      <rect x={44} y={36} width={320} height={236} rx={4} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" strokeWidth={1.6} filter="url(#hfz-shadow)" />
      <Label x={204} y={24} anchor="middle" size={11} bold color="dark">{labels.evenPage}</Label>

      {/* Header zone */}
      <rect x={60} y={50} width={288} height={30} rx={4} fill={blue.fill} stroke={blue.stroke} strokeWidth={1.3} />
      <Label x={72} y={69} size={9.5} mono bold color="blue">{labels.leftFolio}</Label>
      <Label x={336} y={69} anchor="end" size={9.5} color="blue">{labels.bookTitle}</Label>

      {/* Body lines */}
      <rect x={60} y={92} width={288} height={124} rx={4} fill="none" stroke="var(--svg-legend-stroke)" strokeDasharray="4 3" />
      <Label x={204} y={158} anchor="middle" size={10} color="light">{labels.bodyArea}</Label>

      {/* Footer zone */}
      <rect x={60} y={228} width={288} height={30} rx={4} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.3} />
      <Label x={72} y={247} size={9.5} mono bold color="orange">{labels.footerZone}</Label>

      {/* Spine */}
      <line x1={390} y1={32} x2={390} y2={276} stroke="var(--svg-stroke)" strokeWidth={1.5} strokeDasharray="5 4" />

      {/* Odd (right) page */}
      <rect x={416} y={36} width={320} height={236} rx={4} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" strokeWidth={1.6} filter="url(#hfz-shadow)" />
      <Label x={576} y={24} anchor="middle" size={11} bold color="dark">{labels.oddPage}</Label>

      {/* Header zone */}
      <rect x={432} y={50} width={288} height={30} rx={4} fill={blue.fill} stroke={blue.stroke} strokeWidth={1.3} />
      <Label x={444} y={69} size={9.5} color="blue">{labels.chapterTitle}</Label>
      <Label x={708} y={69} anchor="end" size={9.5} mono bold color="blue">{labels.rightFolio}</Label>

      {/* Body lines */}
      <rect x={432} y={92} width={288} height={124} rx={4} fill="none" stroke="var(--svg-legend-stroke)" strokeDasharray="4 3" />
      <Label x={576} y={158} anchor="middle" size={10} color="light">{labels.bodyArea}</Label>

      {/* Footer zone */}
      <rect x={432} y={228} width={288} height={30} rx={4} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.3} />
      <Label x={708} y={247} anchor="end" size={9.5} mono bold color="orange">{labels.headerZone}</Label>
    </Figure>
  );
}
