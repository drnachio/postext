import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface PostextBundleStructureLabels {
  title: string;
  desc?: string;
  caption?: string;
  archiveTitle: string;
  presetDesc: string;
  chaptersDesc: string;
  fontsDesc: string;
  resourcesDesc: string;
  editionsTitle: string;
  editions: [string, string, string];
  note: string;
}

export function PostextBundleStructure({ labels }: { labels: PostextBundleStructureLabels }) {
  const blue = colorTokens.blue;
  const orange = colorTokens.orange;
  const teal = colorTokens.teal;

  const entries = [
    { path: "preset.json", desc: labels.presetDesc, color: "blue" as const },
    { path: "chapters/<lang>/*.md", desc: labels.chaptersDesc, color: "orange" as const },
    { path: "fonts/*.woff2", desc: labels.fontsDesc, color: "green" as const },
    { path: "resources/*.svg, *.png", desc: labels.resourcesDesc, color: "teal" as const },
  ];

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 800 280" maxWidth={800}>
      <defs>
        <DropShadowDef id="pbs-shadow" />
        <ArrowMarker id="pbs-arrow" color={blue.stroke} />
      </defs>

      {/* Archive container */}
      <Box x={24} y={22} width={450} height={236} color="blue" rx={10} filter="url(#pbs-shadow)" />
      <Label x={46} y={48} size={12} mono bold color="blue">{labels.archiveTitle}</Label>

      {entries.map((entry, i) => {
        const y = 66 + i * 44;
        const c = colorTokens[entry.color];
        return (
          <g key={entry.path}>
            <rect x={44} y={y} width={410} height={34} rx={5} fill="var(--svg-legend-fill)" stroke={c.stroke} strokeWidth={1.3} />
            <Label x={58} y={y + 21} size={9.5} mono bold color={entry.color}>{entry.path}</Label>
            <Label x={228} y={y + 21} size={9.5} color="dark">{entry.desc}</Label>
          </g>
        );
      })}

      {/* Arrow */}
      <line x1={478} y1={140} x2={536} y2={140} stroke={blue.stroke} strokeWidth={2.2} markerEnd="url(#pbs-arrow)" />

      {/* Right: Output editions */}
      <Box x={544} y={22} width={232} height={236} color="green" rx={10} filter="url(#pbs-shadow)" />
      <Label x={660} y={48} anchor="middle" size={11.5} bold color="green">{labels.editionsTitle}</Label>

      {labels.editions.map((ed, i) => {
        const y = 68 + i * 48;
        const palette = [blue, orange, teal][i]!;
        return (
          <g key={ed}>
            <rect x={564} y={y} width={192} height={36} rx={5} fill={palette.fill} stroke={palette.stroke} strokeWidth={1.4} />
            <Label x={660} y={y + 22} anchor="middle" size={10} bold color={(["blue", "orange", "teal"] as const)[i]}>{ed}</Label>
          </g>
        );
      })}
      <Label x={660} y={236} anchor="middle" size={9} color="mid">{labels.note}</Label>
    </Figure>
  );
}
