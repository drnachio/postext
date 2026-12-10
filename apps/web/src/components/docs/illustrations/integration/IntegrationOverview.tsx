import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface IntegrationOverviewLabels {
  title: string;
  desc?: string;
  caption?: string;
  appTitle: string;
  appSub: string;
  coreTitle: string;
  coreSub: string;
  surfaces: { title: string; pkg: string; desc: string }[];
}

export function IntegrationOverview({ labels }: { labels: IntegrationOverviewLabels }) {
  const blue = colorTokens.blue;
  const colors = ["green", "orange", "purple"] as const;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 820 264" maxWidth={820}>
      <defs>
        <DropShadowDef id="io-shadow" />
        <ArrowMarker id="io-arrow" />
      </defs>

      {/* Left: Your App */}
      <Box x={20} y={76} width={174} height={112} color="blue" rx={8} filter="url(#io-shadow)" />
      <Label x={107} y={124} anchor="middle" size={12} bold color="blue">{labels.appTitle}</Label>
      <Label x={107} y={144} anchor="middle" size={9} color="mid">{labels.appSub}</Label>

      <line x1={196} y1={132} x2={242} y2={132} stroke={blue.stroke} strokeWidth={2} markerEnd="url(#io-arrow)" />

      {/* Center: Core engine */}
      <Box x={248} y={64} width={196} height={136} color="teal" rx={8} filter="url(#io-shadow)" />
      <Label x={346} y={114} anchor="middle" size={12} bold color="teal">{labels.coreTitle}</Label>
      <Label x={346} y={136} anchor="middle" size={9} mono color="mid">{labels.coreSub}</Label>
      <Label x={346} y={162} anchor="middle" size={9} mono bold color="teal">{"buildDocument() → VDT"}</Label>

      {/* Right: Integration surfaces */}
      {labels.surfaces.slice(0, 3).map((s, i) => {
        const y = 22 + i * 78;
        const cy = y + 32;
        const col = colors[i % colors.length]!;
        const tok = colorTokens[col];
        return (
          <g key={s.title}>
            <path d={`M444 132 C478 132 478 ${cy} 510 ${cy}`} fill="none" stroke={tok.stroke} strokeWidth={1.8} markerEnd="url(#io-arrow)" />
            <Box x={516} y={y} width={284} height={64} color={col} rx={7} filter="url(#io-shadow)" />
            <Label x={534} y={y + 24} size={11} bold color={col}>{s.title}</Label>
            <Label x={782} y={y + 24} anchor="end" size={8.5} mono bold color="mid">{s.pkg}</Label>
            <Label x={534} y={y + 46} size={9.2} color="dark">{s.desc}</Label>
          </g>
        );
      })}
    </Figure>
  );
}
