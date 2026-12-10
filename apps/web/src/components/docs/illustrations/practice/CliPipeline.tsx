import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface CliPipelineLabels {
  title: string;
  desc?: string;
  caption?: string;
  inputTitle: string;
  inputSub: string;
  commands: { cmd: string; role: string }[];
  outputsTitle: string;
  outputsSub: string;
}

export function CliPipeline({ labels }: { labels: CliPipelineLabels }) {
  const blue = colorTokens.blue;
  const orange = colorTokens.orange;
  const purple = colorTokens.purple;
  const cmdColors = ["orange", "purple", "teal"] as const;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 820 250" maxWidth={820}>
      <defs>
        <DropShadowDef id="cli-shadow" />
        <ArrowMarker id="cli-arrow" />
      </defs>

      {/* Source folder */}
      <Box x={20} y={64} width={196} height={122} color="blue" rx={8} filter="url(#cli-shadow)" />
      <Label x={118} y={108} anchor="middle" size={12} bold color="blue">{labels.inputTitle}</Label>
      <Label x={118} y={130} anchor="middle" size={9} mono color="mid">{labels.inputSub}</Label>
      <Label x={118} y={154} anchor="middle" size={8.5} mono color="blue">{"preset.json + *.md"}</Label>

      {/* Commands stack */}
      {labels.commands.slice(0, 3).map((item, i) => {
        const y = 22 + i * 74;
        const cy = y + 30;
        const col = cmdColors[i % cmdColors.length]!;
        const c = colorTokens[col];
        return (
          <g key={item.cmd}>
            <path d={`M216 125 C248 125 248 ${cy} 280 ${cy}`} fill="none" stroke={c.stroke} strokeWidth={1.8} markerEnd="url(#cli-arrow)" />
            <Box x={286} y={y} width={262} height={60} color={col} rx={7} filter="url(#cli-shadow)" />
            <Label x={304} y={y + 25} size={10.5} mono bold color={col}>{item.cmd}</Label>
            <Label x={304} y={y + 44} size={9.5} color="dark">{item.role}</Label>
            <path d={`M548 ${cy} C578 ${cy} 578 125 606 125`} fill="none" stroke={c.stroke} strokeWidth={1.8} markerEnd="url(#cli-arrow)" />
          </g>
        );
      })}

      {/* Outputs */}
      <Box x={612} y={50} width={188} height={150} color="green" rx={8} filter="url(#cli-shadow)" />
      <Label x={706} y={84} anchor="middle" size={11.5} bold color="green">{labels.outputsTitle}</Label>
      <Label x={706} y={102} anchor="middle" size={9} color="mid">{labels.outputsSub}</Label>
      {[
        { label: "libro.pdf", c: pinkOr(blue) },
        { label: "libro.epub / .html", c: orange },
        { label: "report.json", c: purple },
      ].map((o, idx) => (
        <g key={o.label}>
          <rect x={630} y={114 + idx * 26} width={152} height={20} rx={4} fill="var(--svg-legend-fill)" stroke={o.c.stroke} strokeWidth={1} />
          <Label x={706} y={128 + idx * 26} anchor="middle" size={8.8} mono bold color="dark">{o.label}</Label>
        </g>
      ))}
    </Figure>
  );
}

function pinkOr(tok: typeof colorTokens.blue) {
  return tok;
}
