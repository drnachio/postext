import { Figure } from "../Figure";
import { Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface DirectivesOverviewLabels {
  title: string;
  desc?: string;
  caption?: string;
  containerTitle: string;
  containerSyntax: string;
  containerItems: string[];
  leafTitle: string;
  leafSyntax: string;
  leafItems: string[];
  inlineTitle: string;
  inlineSyntax: string;
  inlineItems: string[];
}

export function DirectivesOverview({ labels }: { labels: DirectivesOverviewLabels }) {
  const cols = [
    { x: 20, color: "blue" as const, title: labels.containerTitle, syntax: labels.containerSyntax, items: labels.containerItems },
    { x: 286, color: "orange" as const, title: labels.leafTitle, syntax: labels.leafSyntax, items: labels.leafItems },
    { x: 552, color: "green" as const, title: labels.inlineTitle, syntax: labels.inlineSyntax, items: labels.inlineItems },
  ];

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 820 264" maxWidth={820}>
      <defs>
        <DropShadowDef id="do-shadow" />
      </defs>
      {cols.map((col) => {
        const tok = colorTokens[col.color];
        return (
          <g key={col.title}>
            <Box x={col.x} y={20} width={248} height={224} color={col.color} rx={8} filter="url(#do-shadow)" />
            <Label x={col.x + 124} y={46} anchor="middle" size={12} bold color={col.color}>{col.title}</Label>
            <rect x={col.x + 22} y={58} width={204} height={26} rx={5} fill="var(--svg-legend-fill)" stroke={tok.stroke} strokeWidth={1.3} />
            <Label x={col.x + 124} y={75} anchor="middle" size={9.5} mono bold color={col.color}>{col.syntax}</Label>
            {col.items.map((item, idx) => (
              <g key={idx}>
                <circle cx={col.x + 26} cy={108 + idx * 28} r={3.5} fill={tok.stroke} />
                <Label x={col.x + 38} y={112 + idx * 28} size={9.5} color="dark">{item}</Label>
              </g>
            ))}
          </g>
        );
      })}
    </Figure>
  );
}
