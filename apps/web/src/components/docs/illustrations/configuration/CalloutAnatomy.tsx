import { getTranslations } from "next-intl/server";
import { Figure } from "../Figure";
import { Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface CalloutAnatomyLabels {
  title: string;
  desc?: string;
  caption?: string;
  calloutTitle: string;
  accentBar: string;
  headerTab: string;
  bodyCopy: string;
  inlineTitle: string;
  chipLabel: string;
  spanLabel: string;
  paraStyleLabel: string;
}

export async function CalloutAnatomy({ labels }: { labels: CalloutAnatomyLabels }) {
  const t = await getTranslations("DocsIllustrations");
  const blue = colorTokens.blue;
  const orange = colorTokens.orange;
  const purple = colorTokens.purple;
  const green = colorTokens.green;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 800 264" maxWidth={800}>
      <defs>
        <DropShadowDef id="ca-shadow" />
      </defs>

      {/* Left: Callout anatomy */}
      <Box x={20} y={20} width={380} height={224} color="blue" rx={8} filter="url(#ca-shadow)" />
      <Label x={210} y={44} anchor="middle" size={11.5} bold color="blue">{labels.calloutTitle}</Label>

      {/* Rendered callout sample */}
      <rect x={54} y={76} width={314} height={134} rx={6} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" strokeWidth={1.4} />
      {/* Left accent stripe */}
      <rect x={54} y={76} width={7} height={134} rx={3} fill={blue.stroke} />
      {/* Header tab */}
      <rect x={76} y={64} width={114} height={22} rx={4} fill={blue.fill} stroke={blue.stroke} strokeWidth={1.4} />
      <Label x={133} y={79} anchor="middle" size={9} bold color="blue">{labels.headerTab}</Label>

      {/* Callout body lines */}
      <Label x={78} y={114} size={9.5} bold color="dark">{labels.bodyCopy}</Label>
      {[128, 142, 156, 170].map((y, idx) => (
        <rect key={y} x={78} y={y} width={idx === 3 ? 190 : 264} height={5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.55} />
      ))}

      {/* Accent bar annotation */}
      <Label x={78} y={196} size={8.5} mono bold color="blue">{`← ${labels.accentBar}`}</Label>

      {/* Right: Inline & paragraph style tokens */}
      <Box x={422} y={20} width={358} height={224} color="orange" rx={8} filter="url(#ca-shadow)" />
      <Label x={601} y={44} anchor="middle" size={11.5} bold color="orange">{labels.inlineTitle}</Label>

      {/* Chip example */}
      <rect x={446} y={64} width={310} height={46} rx={6} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" />
      <rect x={460} y={76} width={88} height={22} rx={11} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.4} />
      <Label x={504} y={91} anchor="middle" size={9} mono bold color="orange">{`:chip[${t("calloutChipWord")}]`}</Label>
      <Label x={562} y={91} size={9.5} color="dark">{labels.chipLabel}</Label>

      {/* Span example */}
      <rect x={446} y={122} width={310} height={46} rx={6} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" />
      <rect x={460} y={134} width={96} height={22} rx={4} fill={purple.fill} stroke={purple.stroke} strokeWidth={1.4} />
      <Label x={508} y={149} anchor="middle" size={9} mono bold color="purple">{`:span[${t("calloutSpanWord")}]`}</Label>
      <Label x={570} y={149} size={9.5} color="dark">{labels.spanLabel}</Label>

      {/* Paragraph style example */}
      <rect x={446} y={180} width={310} height={46} rx={6} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" />
      <rect x={460} y={192} width={104} height={22} rx={4} fill={green.fill} stroke={green.stroke} strokeWidth={1.4} />
      <Label x={512} y={207} anchor="middle" size={9} mono bold color="green">{":::paragraphs"}</Label>
      <Label x={578} y={207} size={9.5} color="dark">{labels.paraStyleLabel}</Label>
    </Figure>
  );
}
