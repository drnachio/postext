import { Figure } from "../Figure";
import { ArrowMarker, DropShadowDef, Label, colorTokens } from "../primitives";

export interface TablePaginationFlowLabels {
  title: string;
  desc?: string;
  caption?: string;
  page1: string;
  page2: string;
  captionTitle: string;
  headerRow: string;
  repeatedHeader: string;
  continuedNotice: string;
  rowsLabel: string;
}

export function TablePaginationFlow({ labels }: { labels: TablePaginationFlowLabels }) {
  const blue = colorTokens.blue;
  const orange = colorTokens.orange;
  const green = colorTokens.green;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 780 280" maxWidth={780}>
      <defs>
        <DropShadowDef id="tpf-shadow" />
        <ArrowMarker id="tpf-arrow" color={blue.stroke} />
      </defs>

      {/* Page 1 */}
      <rect x={30} y={32} width={316} height={224} rx={6} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" strokeWidth={1.6} filter="url(#tpf-shadow)" />
      <Label x={188} y={22} anchor="middle" size={11} bold color="dark">{labels.page1}</Label>

      {/* Table caption */}
      <Label x={48} y={56} size={9.5} bold color="green">{labels.captionTitle}</Label>

      {/* Table header */}
      <rect x={48} y={66} width={280} height={28} rx={4} fill={blue.fill} stroke={blue.stroke} strokeWidth={1.5} />
      <Label x={188} y={84} anchor="middle" size={9.5} bold color="blue">{labels.headerRow}</Label>

      {/* Rows 1..4 */}
      {[102, 130, 158, 186].map((y, idx) => (
        <g key={y}>
          <rect x={48} y={y} width={280} height={22} rx={3} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" />
          <Label x={60} y={y + 15} size={9} color="mid">{`${labels.rowsLabel} ${idx + 1}`}</Label>
          <rect x={160} y={y + 8} width={60} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.5} />
          <rect x={240} y={y + 8} width={72} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.5} />
        </g>
      ))}

      {/* Continued notice */}
      <rect x={144} y={220} width={184} height={22} rx={4} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.2} />
      <Label x={236} y={235} anchor="middle" size={9} bold color="orange">{labels.continuedNotice}</Label>

      {/* Flow arrow across page break */}
      <path d="M352 146 H426" fill="none" stroke={blue.stroke} strokeWidth={2.2} strokeDasharray="5 3" markerEnd="url(#tpf-arrow)" />

      {/* Page 2 */}
      <rect x={434} y={32} width={316} height={224} rx={6} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" strokeWidth={1.6} filter="url(#tpf-shadow)" />
      <Label x={592} y={22} anchor="middle" size={11} bold color="dark">{labels.page2}</Label>

      {/* Repeated table header */}
      <rect x={452} y={54} width={280} height={28} rx={4} fill={blue.fill} stroke={blue.stroke} strokeWidth={1.8} />
      <Label x={592} y={72} anchor="middle" size={9.5} bold color="blue">{labels.repeatedHeader}</Label>

      {/* Remaining rows 5..7 */}
      {[90, 118, 146].map((y, idx) => (
        <g key={y}>
          <rect x={452} y={y} width={280} height={22} rx={3} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" />
          <Label x={464} y={y + 15} size={9} color="mid">{`${labels.rowsLabel} ${idx + 5}`}</Label>
          <rect x={564} y={y + 8} width={60} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.5} />
          <rect x={644} y={y + 8} width={72} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.5} />
        </g>
      ))}

      {/* Prose resuming smoothly below */}
      {[190, 204, 218, 232].map((y, i) => (
        <rect key={y} x={452} y={y} width={i === 3 ? 170 : 280} height={5} rx={1.5} fill={green.stroke} opacity={0.4} />
      ))}
    </Figure>
  );
}
