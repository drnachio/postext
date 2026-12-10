import { Figure } from "../Figure";
import { Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface SpecialInksDieCutsLabels {
  title: string;
  desc?: string;
  caption?: string;
  platesTitle: string;
  cmykPlate: string;
  spotPlate: string;
  varnishPlate: string;
  dieLinePlate: string;
  cutoutTitle: string;
  cutoutSub: string;
  dieHole: string;
  textWrap: string;
}

export function SpecialInksDieCuts({ labels }: { labels: SpecialInksDieCutsLabels }) {
  const blue = colorTokens.blue;
  const orange = colorTokens.orange;
  const pink = colorTokens.pink;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 800 280" maxWidth={800}>
      <defs>
        <DropShadowDef id="sid-shadow" />
      </defs>

      {/* Left: Ink separation stack */}
      <Box x={20} y={20} width={368} height={240} color="blue" rx={8} filter="url(#sid-shadow)" />
      <Label x={204} y={46} anchor="middle" size={11.5} bold color="blue">{labels.platesTitle}</Label>

      {[
        { y: 66, label: labels.cmykPlate, color: "blue" as const, tag: "CMYK" },
        { y: 112, label: labels.spotPlate, color: "orange" as const, tag: "SPOT" },
        { y: 158, label: labels.varnishPlate, color: "purple" as const, tag: "UV / FOIL" },
        { y: 204, label: labels.dieLinePlate, color: "pink" as const, tag: "DIE LINE" },
      ].map((layer) => {
        const c = colorTokens[layer.color];
        return (
          <g key={layer.tag}>
            <rect x={42} y={layer.y} width={324} height={36} rx={5} fill="var(--svg-legend-fill)" stroke={c.stroke} strokeWidth={1.5} />
            <rect x={52} y={layer.y + 8} width={74} height={20} rx={4} fill={c.fill} stroke={c.stroke} strokeWidth={1} />
            <Label x={89} y={layer.y + 21} anchor="middle" size={8.5} mono bold color={layer.color}>{layer.tag}</Label>
            <Label x={138} y={layer.y + 22} size={9.5} color="dark">{layer.label}</Label>
          </g>
        );
      })}

      {/* Right: Die-cut hole with live text wrap exclusion */}
      <Box x={412} y={20} width={368} height={240} color="pink" rx={8} filter="url(#sid-shadow)" />
      <Label x={596} y={46} anchor="middle" size={11.5} bold color="pink">{labels.cutoutTitle}</Label>
      <Label x={596} y={62} anchor="middle" size={9} color="mid">{labels.cutoutSub}</Label>

      {/* Page sheet with circular cutout */}
      <rect x={448} y={78} width={296} height={162} rx={14} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" strokeWidth={1.6} />

      {/* Top full lines */}
      <rect x={466} y={92} width={260} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
      <rect x={466} y={104} width={260} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />

      {/* Wrapped lines around circular die cut */}
      <rect x={466} y={120} width={96} height={5} rx={1.5} fill={blue.stroke} opacity={0.75} />
      <rect x={630} y={120} width={96} height={5} rx={1.5} fill={blue.stroke} opacity={0.75} />
      <rect x={466} y={134} width={84} height={5} rx={1.5} fill={blue.stroke} opacity={0.75} />
      <rect x={642} y={134} width={84} height={5} rx={1.5} fill={blue.stroke} opacity={0.75} />
      <rect x={466} y={148} width={82} height={5} rx={1.5} fill={blue.stroke} opacity={0.75} />
      <rect x={644} y={148} width={82} height={5} rx={1.5} fill={blue.stroke} opacity={0.75} />
      <rect x={466} y={162} width={88} height={5} rx={1.5} fill={blue.stroke} opacity={0.75} />
      <rect x={638} y={162} width={88} height={5} rx={1.5} fill={blue.stroke} opacity={0.75} />
      <rect x={466} y={176} width={100} height={5} rx={1.5} fill={blue.stroke} opacity={0.75} />
      <rect x={626} y={176} width={100} height={5} rx={1.5} fill={blue.stroke} opacity={0.75} />

      {/* Bottom full lines */}
      <rect x={466} y={196} width={260} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />
      <rect x={466} y={208} width={210} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.6} />

      {/* Die cut circle + safety ring */}
      <circle cx={596} cy={150} r={42} fill="none" stroke={orange.stroke} strokeWidth={1.2} strokeDasharray="3 3" />
      <circle cx={596} cy={150} r={32} fill={pink.fill} stroke={pink.stroke} strokeWidth={2} strokeDasharray="5 3" />
      <Label x={596} y={153} anchor="middle" size={9} bold color="pink">{labels.dieHole}</Label>
      <Label x={596} y={230} anchor="middle" size={8.8} bold color="blue">{labels.textWrap}</Label>
    </Figure>
  );
}
