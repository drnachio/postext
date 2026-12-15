import { getTranslations } from "next-intl/server";
import { Figure } from "../Figure";
import { ArrowMarker, Box, DropShadowDef, Label, colorTokens } from "../primitives";

export interface ComposedPageAnatomyLabels {
  title: string;
  desc?: string;
  caption?: string;
  templateTitle: string;
  templateSub: string;
  markdownTitle: string;
  markdownSub: string;
  outputTitle: string;
  outputSub: string;
  slotHeader: string;
  slotMain: string;
  slotCard: string;
  slotPhoto: string;
  plus: string;
  equals: string;
}

export async function ComposedPageAnatomy({ labels }: { labels: ComposedPageAnatomyLabels }) {
  const t = await getTranslations("DocsIllustrations");
  const blue = colorTokens.blue;
  const orange = colorTokens.orange;
  const green = colorTokens.green;
  const pink = colorTokens.pink;
  const cardSlot = labels.slotCard.replace(/^slot:\s*/i, "").trim();
  const photoSlot = labels.slotPhoto.replace(/^slot:\s*/i, "").trim();

  return (
    <Figure title={labels.title} desc={labels.desc} caption={labels.caption} viewBox="0 0 820 310" maxWidth={820}>
      <defs>
        <DropShadowDef id="cpa-shadow" />
        <ArrowMarker id="cpa-arrow" />
      </defs>

      {/* Left: Template blueprint */}
      <Box x={20} y={24} width={220} height={262} color="blue" rx={8} filter="url(#cpa-shadow)" />
      <Label x={130} y={48} anchor="middle" size={12} bold color="blue">{labels.templateTitle}</Label>
      <Label x={130} y={64} anchor="middle" size={9.5} mono color="mid">{labels.templateSub}</Label>

      {/* Mini wireframe slots */}
      <rect x={40} y={80} width={180} height={36} rx={4} fill="var(--svg-legend-fill)" stroke={blue.stroke} strokeWidth={1.5} strokeDasharray="4 3" />
      <Label x={130} y={102} anchor="middle" size={9.5} mono bold color="blue">{labels.slotHeader}</Label>

      <rect x={40} y={126} width={104} height={88} rx={4} fill="var(--svg-legend-fill)" stroke={green.stroke} strokeWidth={1.5} strokeDasharray="4 3" />
      <Label x={92} y={174} anchor="middle" size={9.5} mono bold color="green">{labels.slotMain}</Label>

      <rect x={152} y={126} width={68} height={88} rx={4} fill="var(--svg-legend-fill)" stroke={orange.stroke} strokeWidth={1.5} strokeDasharray="4 3" />
      <Label x={186} y={174} anchor="middle" size={9.5} mono bold color="orange">{labels.slotCard}</Label>

      <rect x={40} y={224} width={180} height={44} rx={4} fill="var(--svg-legend-fill)" stroke={pink.stroke} strokeWidth={1.5} strokeDasharray="4 3" />
      <Label x={130} y={250} anchor="middle" size={9.5} mono bold color="pink">{labels.slotPhoto}</Label>

      {/* Plus badge */}
      <circle cx={266} cy={155} r={14} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" strokeWidth={1.5} />
      <Label x={266} y={160} anchor="middle" size={14} bold color="dark">{labels.plus}</Label>

      {/* Center: Markdown slots */}
      <Box x={292} y={24} width={224} height={262} color="orange" rx={8} filter="url(#cpa-shadow)" />
      <Label x={404} y={48} anchor="middle" size={12} bold color="orange">{labels.markdownTitle}</Label>
      <Label x={404} y={64} anchor="middle" size={9.5} mono color="mid">{labels.markdownSub}</Label>

      <rect x={308} y={80} width={192} height={188} rx={5} fill="var(--svg-legend-fill)" stroke="var(--svg-legend-stroke)" strokeWidth={1} />
      <Label x={318} y={100} size={9} mono bold color="blue">{`::::page{template="${t("composedTemplate")}"}`}</Label>
      <Label x={318} y={120} size={9} mono color="dark">{`# ${t("composedHeading")}`}</Label>
      <Label x={318} y={142} size={9} mono bold color="green">{t("composedFlow")}</Label>
      <Label x={318} y={164} size={9} mono bold color="orange">{`:::frame{slot="${cardSlot}"}`}</Label>
      <Label x={328} y={180} size={8.5} mono color="mid">{t("composedFeatured")}</Label>
      <Label x={318} y={196} size={9} mono bold color="orange">{":::"}</Label>
      <Label x={318} y={218} size={9} mono bold color="pink">{`::resource{slot="${photoSlot}"}`}</Label>
      <Label x={318} y={248} size={9} mono bold color="blue">{"::::"}</Label>

      {/* Arrow to result */}
      <line x1={520} y1={155} x2={568} y2={155} stroke="var(--svg-stroke)" strokeWidth={2} markerEnd="url(#cpa-arrow)" />
      <Label x={544} y={144} anchor="middle" size={9.5} bold color="mid">{labels.equals}</Label>

      {/* Right: Composed page output */}
      <Box x={576} y={24} width={224} height={262} color="green" rx={8} filter="url(#cpa-shadow)" />
      <Label x={688} y={48} anchor="middle" size={12} bold color="green">{labels.outputTitle}</Label>
      <Label x={688} y={64} anchor="middle" size={9.5} color="mid">{labels.outputSub}</Label>

      {/* Mini composed page */}
      <rect x={600} y={78} width={176} height={192} rx={3} fill="var(--svg-legend-fill)" stroke="var(--svg-stroke)" strokeWidth={1.5} />
      <rect x={600} y={78} width={176} height={36} rx={3} fill={blue.stroke} opacity={0.85} />
      <rect x={612} y={90} width={92} height={6} rx={2} fill="#ffffff" />
      <rect x={612} y={100} width={54} height={4} rx={1.5} fill="#ffffff" opacity={0.7} />

      {/* Flow column text lines */}
      {[126, 136, 146, 156, 166, 176, 186, 196].map((y, idx) => (
        <rect key={y} x={610} y={y} width={idx === 7 ? 56 : 86} height={4.5} rx={1.5} fill="var(--svg-mid-text)" opacity={0.65} />
      ))}

      {/* Side callout card */}
      <rect x={704} y={124} width={62} height={80} rx={3} fill={orange.fill} stroke={orange.stroke} strokeWidth={1.2} />
      <rect x={710} y={132} width={38} height={4.5} rx={1.5} fill={orange.stroke} />
      {[144, 153, 162, 171, 180].map((y) => (
        <rect key={y} x={710} y={y} width={48} height={3.5} rx={1} fill="var(--svg-mid-text)" opacity={0.65} />
      ))}

      {/* Bottom figure band */}
      <rect x={610} y={214} width={156} height={44} rx={3} fill={pink.fill} stroke={pink.stroke} strokeWidth={1.2} />
      <circle cx={632} cy={236} r={10} fill={pink.stroke} opacity={0.65} />
      <rect x={652} y={226} width={96} height={5} rx={1.5} fill={pink.text} opacity={0.75} />
      <rect x={652} y={237} width={74} height={4} rx={1.5} fill="var(--svg-mid-text)" opacity={0.65} />
    </Figure>
  );
}
