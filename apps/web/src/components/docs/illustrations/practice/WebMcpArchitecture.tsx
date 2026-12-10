import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface WebMcpArchitectureLabels {
  title: string;
  desc?: string;
  caption?: string;
  agentTitle: string;
  agentSub: string;
  toolsTitle: string;
  tools: [string, string, string];
  siteTitle: string;
  siteSub: string;
  reqLabel: string;
  resLabel: string;
}

export function WebMcpArchitecture({ labels }: { labels: WebMcpArchitectureLabels }) {
  const blue = colorTokens.blue;
  const orange = colorTokens.orange;
  const green = colorTokens.green;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 820 250" maxWidth={820}>
      <defs>
        <DropShadowDef id="wmcp-shadow" />
        <ArrowMarker id="wmcp-blue" color={blue.stroke} />
        <ArrowMarker id="wmcp-green" color={green.stroke} />
      </defs>

      {/* Left: AI agent in browser */}
      <Box x={20} y={52} width={196} height={146} color="purple" rx={8} filter="url(#wmcp-shadow)" />
      <Label x={118} y={114} anchor="middle" size={12} bold color="purple">{labels.agentTitle}</Label>
      <Label x={118} y={136} anchor="middle" size={9.5} color="mid">{labels.agentSub}</Label>

      {/* Arrows left <-> center */}
      <line x1={220} y1={104} x2={290} y2={104} stroke={blue.stroke} strokeWidth={2} markerEnd="url(#wmcp-blue)" />
      <Label x={255} y={94} anchor="middle" size={8.5} bold color="blue">{labels.reqLabel}</Label>
      <line x1={290} y1={146} x2={220} y2={146} stroke={green.stroke} strokeWidth={2} markerEnd="url(#wmcp-green)" />
      <Label x={255} y={164} anchor="middle" size={8.5} bold color="green">{labels.resLabel}</Label>

      {/* Center: WebMCP tool contract */}
      <Box x={296} y={24} width={236} height={202} color="blue" rx={8} filter="url(#wmcp-shadow)" />
      <Label x={414} y={50} anchor="middle" size={11.5} bold color="blue">{labels.toolsTitle}</Label>
      {labels.tools.map((tool, i) => (
        <g key={tool}>
          <rect x={316} y={68 + i * 48} width={196} height={36} rx={5} fill="var(--svg-legend-fill)" stroke={orange.stroke} strokeWidth={1.3} />
          <Label x={414} y={90 + i * 48} anchor="middle" size={9.2} mono bold color="orange">{tool}</Label>
        </g>
      ))}

      {/* Arrows center <-> right */}
      <line x1={536} y1={104} x2={600} y2={104} stroke={blue.stroke} strokeWidth={2} markerEnd="url(#wmcp-blue)" />
      <line x1={600} y1={146} x2={536} y2={146} stroke={green.stroke} strokeWidth={2} markerEnd="url(#wmcp-green)" />

      {/* Right: Live Postext page / Sandbox */}
      <Box x={604} y={52} width={196} height={146} color="green" rx={8} filter="url(#wmcp-shadow)" />
      <Label x={702} y={114} anchor="middle" size={12} bold color="green">{labels.siteTitle}</Label>
      <Label x={702} y={136} anchor="middle" size={9.5} color="mid">{labels.siteSub}</Label>
    </Figure>
  );
}
