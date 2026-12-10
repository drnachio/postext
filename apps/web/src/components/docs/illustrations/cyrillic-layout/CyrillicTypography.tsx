import { Figure } from "../Figure";
import { Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface CyrillicTypographyLabels {
  title: string;
  desc?: string;
  caption?: string;
  quotesTitle: string;
  quotesSample: string;
  quotesNote: string;
  dashTitle: string;
  dashSample: string;
  dashNote: string;
  hyphenTitle: string;
  hyphenSample: string;
  hyphenNote: string;
}

export function CyrillicTypography({ labels }: { labels: CyrillicTypographyLabels }) {
  const cols = [
    { x: 20, color: "blue" as const, title: labels.quotesTitle, sample: labels.quotesSample, note: labels.quotesNote },
    { x: 286, color: "orange" as const, title: labels.dashTitle, sample: labels.dashSample, note: labels.dashNote },
    { x: 552, color: "green" as const, title: labels.hyphenTitle, sample: labels.hyphenSample, note: labels.hyphenNote },
  ];

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 820 206" maxWidth={820}>
      <defs>
        <DropShadowDef id="ct-shadow" />
      </defs>

      {cols.map((col) => {
        const c = colorTokens[col.color];
        return (
          <g key={col.title}>
            <Box x={col.x} y={20} width={248} height={166} color={col.color} rx={8} filter="url(#ct-shadow)" />
            <Label x={col.x + 124} y={46} anchor="middle" size={11.5} bold color={col.color}>{col.title}</Label>
            <rect x={col.x + 20} y={64} width={208} height={60} rx={6} fill="var(--svg-legend-fill)" stroke={c.stroke} strokeWidth={1.3} />
            <Label x={col.x + 124} y={100} anchor="middle" size={14} bold color="dark">{col.sample}</Label>
            <Label x={col.x + 124} y={154} anchor="middle" size={9.5} color="mid">{col.note}</Label>
          </g>
        );
      })}
    </Figure>
  );
}
