import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface OutputTargetsMatrixLabels {
  title: string;
  desc?: string;
  caption?: string;
  vdtTitle: string;
  vdtSub: string;
  targets: { name: string; sub: string; tag: string }[];
}

export function OutputTargetsMatrix({ labels }: { labels: OutputTargetsMatrixLabels }) {
  const colors = ["blue", "orange", "pink", "green", "purple"] as const;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 820 296" maxWidth={820}>
      <defs>
        <DropShadowDef id="otm-shadow" />
        <ArrowMarker id="otm-arrow" />
      </defs>

      {/* Left: Single resolved geometry */}
      <Box x={24} y={78} width={210} height={140} color="teal" rx={10} filter="url(#otm-shadow)" />
      <Label x={129} y={136} anchor="middle" size={13} bold color="teal">{labels.vdtTitle}</Label>
      <Label x={129} y={158} anchor="middle" size={9.5} color="mid">{labels.vdtSub}</Label>

      {/* Branch arrows */}
      {labels.targets.slice(0, 5).map((target, i) => {
        const y = 20 + i * 54;
        const cy = y + 21;
        const colorKey = colors[i % colors.length]!;
        const tok = colorTokens[colorKey];
        return (
          <g key={target.name}>
            <path d={`M234 148 C286 148 286 ${cy} 336 ${cy}`} fill="none" stroke={tok.stroke} strokeWidth={1.8} markerEnd="url(#otm-arrow)" />
            <Box x={342} y={y} width={452} height={42} color={colorKey} rx={6} filter="url(#otm-shadow)" />
            <Label x={360} y={y + 25} size={11} bold color={colorKey}>{target.name}</Label>
            <Label x={492} y={y + 25} size={9.5} color="dark">{target.sub}</Label>
            <rect x={696} y={y + 10} width={84} height={22} rx={11} fill="var(--svg-legend-fill)" stroke={tok.stroke} strokeWidth={1.1} />
            <Label x={738} y={y + 24} anchor="middle" size={8.5} mono bold color={colorKey}>{target.tag}</Label>
          </g>
        );
      })}
    </Figure>
  );
}
