import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface SandboxDesignChecksLabels {
  title: string;
  desc?: string;
  caption?: string;
  pageTitle: string;
  panelTitle: string;
  checks: { severity: "error" | "warn" | "ok"; name: string; detail: string }[];
  jumpHint: string;
}

export function SandboxDesignChecks({ labels }: { labels: SandboxDesignChecksLabels }) {
  const pink = colorTokens.pink;
  const orange = colorTokens.orange;
  const green = colorTokens.green;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 800 264" maxWidth={800}>
      <defs>
        <DropShadowDef id="sdc-shadow" />
        <ArrowMarker id="sdc-pink" color={pink.stroke} />
      </defs>

      {/* Left: Page preview with highlighted warning marker */}
      <Box x={24} y={22} width={300} height={220} color="blue" rx={8} filter="url(#sdc-shadow)" />
      <Label x={174} y={46} anchor="middle" size={11} bold color="blue">{labels.pageTitle}</Label>

      <rect x={54} y={60} width={240} height={164} rx={4} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" strokeWidth={1.4} />
      {[74, 86, 98, 110, 122].map((y) => (
        <rect key={y} x={70} y={y} width={208} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.55} />
      ))}
      {/* Highlighted overflow box on the page */}
      <rect x={70} y={138} width={208} height={38} rx={4} fill={pink.fill} stroke={pink.stroke} strokeWidth={1.8} strokeDasharray="4 2" />
      <rect x={82} y={148} width={180} height={5} rx={1.5} fill={pink.stroke} opacity={0.8} />
      <rect x={82} y={160} width={140} height={5} rx={1.5} fill={pink.stroke} opacity={0.8} />

      {/* Right: Preflight / Design checks panel */}
      <Box x={386} y={22} width={390} height={220} color="orange" rx={8} filter="url(#sdc-shadow)" />
      <Label x={408} y={48} size={11.5} bold color="orange">{labels.panelTitle}</Label>

      {labels.checks.slice(0, 3).map((chk, i) => {
        const y = 64 + i * 48;
        const col = chk.severity === "error" ? "pink" : chk.severity === "warn" ? "orange" : "green";
        const tok = col === "pink" ? pink : col === "orange" ? orange : green;
        const badge = chk.severity === "error" ? "!" : chk.severity === "warn" ? "▲" : "✓";
        return (
          <g key={chk.name}>
            <rect x={404} y={y} width={354} height={38} rx={5} fill="var(--svg-legend-fill)" stroke={tok.stroke} strokeWidth={1.3} />
            <circle cx={424} cy={y + 19} r={9} fill={tok.fill} stroke={tok.stroke} strokeWidth={1.2} />
            <Label x={424} y={y + 23} anchor="middle" size={9.5} bold color={col}>{badge}</Label>
            <Label x={442} y={y + 16} size={9.5} bold color="dark">{chk.name}</Label>
            <Label x={442} y={y + 30} size={8.5} color="mid">{chk.detail}</Label>
          </g>
        );
      })}
      <Label x={581} y={228} anchor="middle" size={9} bold color="orange">{labels.jumpHint}</Label>

      {/* Connector from first check back to page problem */}
      <path d="M402 84 C348 84 348 156 284 156" fill="none" stroke={pink.stroke} strokeWidth={2} strokeDasharray="5 3" markerEnd="url(#sdc-pink)" />
    </Figure>
  );
}
