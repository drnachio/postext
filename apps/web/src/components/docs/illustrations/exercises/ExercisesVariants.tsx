import { getTranslations } from "next-intl/server";
import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface ExercisesVariantsLabels {
  title: string;
  desc?: string;
  caption?: string;
  sourceTitle: string;
  sourceSub: string;
  studentTitle: string;
  studentLines: [string, string, string];
  teacherTitle: string;
  teacherLines: [string, string, string];
}

export async function ExercisesVariants({ labels }: { labels: ExercisesVariantsLabels }) {
  const t = await getTranslations("DocsIllustrations");
  const blue = colorTokens.blue;
  const green = colorTokens.green;

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 820 270" maxWidth={820}>
      <defs>
        <DropShadowDef id="ev-shadow" />
        <ArrowMarker id="ev-blue" color={blue.stroke} />
        <ArrowMarker id="ev-green" color={green.stroke} />
      </defs>

      {/* Left: Single Markdown exercise source */}
      <Box x={20} y={50} width={236} height={170} color="orange" rx={8} filter="url(#ev-shadow)" />
      <Label x={138} y={76} anchor="middle" size={11.5} bold color="orange">{labels.sourceTitle}</Label>
      <Label x={138} y={92} anchor="middle" size={9} mono color="mid">{labels.sourceSub}</Label>
      <rect x={36} y={104} width={204} height={98} rx={5} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" />
      <Label x={46} y={124} size={9} mono bold color="orange">{":::exercise{type=\"gap\"}"}</Label>
      <Label x={46} y={144} size={8.8} mono color="dark">{t("exerciseGapLine")}</Label>
      <Label x={46} y={164} size={8.8} mono color="green">{":::solution"}</Label>
      <Label x={46} y={180} size={8.5} mono color="mid">{t("exerciseSolutionNote")}</Label>
      <Label x={46} y={194} size={8.8} mono color="orange">{":::"}</Label>

      {/* Branching arrows */}
      <path d="M258 118 C296 118 296 86 334 86" fill="none" stroke={blue.stroke} strokeWidth={2} markerEnd="url(#ev-blue)" />
      <path d="M258 156 C296 156 296 196 334 196" fill="none" stroke={green.stroke} strokeWidth={2} markerEnd="url(#ev-green)" />

      {/* Top right: Student edition */}
      <Box x={342} y={24} width={456} height={104} color="blue" rx={8} filter="url(#ev-shadow)" />
      <Label x={362} y={48} size={11.5} bold color="blue">{labels.studentTitle}</Label>
      {labels.studentLines.map((line, i) => (
        <Label key={i} x={362} y={70 + i * 19} size={9.5} color="dark">{line}</Label>
      ))}

      {/* Bottom right: Teacher edition */}
      <Box x={342} y={144} width={456} height={104} color="green" rx={8} filter="url(#ev-shadow)" />
      <Label x={362} y={168} size={11.5} bold color="green">{labels.teacherTitle}</Label>
      {labels.teacherLines.map((line, i) => (
        <Label key={i} x={362} y={190 + i * 19} size={9.5} color="dark">{line}</Label>
      ))}
    </Figure>
  );
}
