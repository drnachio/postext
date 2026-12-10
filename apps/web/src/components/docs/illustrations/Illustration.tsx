import { CssGapVsEditorial } from "./introduction/CssGapVsEditorial";
import { PretextPostextPipeline } from "./introduction/PretextPostextPipeline";
import { LayoutProcess } from "./introduction/LayoutProcess";
import { SystemArchitecture } from "./architecture/SystemArchitecture";
import { VdtStructure } from "./architecture/VdtStructure";
import { ConvergenceLoop } from "./architecture/ConvergenceLoop";
import { VerticalRhythm } from "./architecture/VerticalRhythm";
import { DataFlow } from "./architecture/DataFlow";
import { ContentModel } from "./architecture/ContentModel";
import { ReferenceResolution } from "./architecture/ReferenceResolution";
import { GreedyVsKnuthPlass } from "./justification/GreedyVsKnuthPlass";
import { BadnessCurve } from "./justification/BadnessCurve";
import { FitnessClasses } from "./justification/FitnessClasses";
import { BoxGluePenalty } from "./justification/BoxGluePenalty";
import { HyphenationExample } from "./justification/HyphenationExample";
import { PageSizes } from "./configuration/PageSizes";
import { TypographyScale } from "./configuration/TypographyScale";
import { ColumnGutter } from "./configuration/ColumnGutter";
import { SpacingScale } from "./configuration/SpacingScale";
import { MarginSystem } from "./configuration/MarginSystem";
import { BlockTypesGallery } from "./document-format/BlockTypesGallery";
import { ListNesting } from "./document-format/ListNesting";
import { InlineFormatting } from "./document-format/InlineFormatting";
import { SandboxLayout } from "./sandbox/SandboxLayout";
import { SandboxSyncFlow } from "./sandbox/SandboxSyncFlow";
import { ContributionAreas } from "./contributing/ContributionAreas";
import { ContributionWorkflow } from "./contributing/ContributionWorkflow";
import { ChinesePageModels } from "./chinese-layout/ChinesePageModels";
import { PunctuationPositions } from "./chinese-layout/PunctuationPositions";
import { PunctuationWidths } from "./chinese-layout/PunctuationWidths";
import { ArabicSpread } from "./arabic-layout/ArabicSpread";
import { BaytLayout } from "./arabic-layout/BaytLayout";
import { YakumonoSpacing } from "./japanese-layout/YakumonoSpacing";
import { BracketPatterns } from "./japanese-layout/BracketPatterns";
import { RubyPlacement } from "./japanese-layout/RubyPlacement";
import { ComicSplit } from "./comics/ComicSplit";
import { ComposedPageAnatomy } from "./composed-pages/ComposedPageAnatomy";
import { ComposedFrameFlow } from "./composed-pages/ComposedFrameFlow";
import { ComposedSpread } from "./composed-pages/ComposedSpread";
import { HeadersFootersZones } from "./configuration/HeadersFootersZones";
import { PageFlowRules } from "./configuration/PageFlowRules";
import { NotesReferencesMap } from "./configuration/NotesReferencesMap";
import { TablePaginationFlow } from "./configuration/TablePaginationFlow";
import { CalloutAnatomy } from "./configuration/CalloutAnatomy";
import { PostextBundleStructure } from "./configuration/PostextBundleStructure";
import { OutputTargetsMatrix } from "./configuration/OutputTargetsMatrix";
import { DirectivesOverview } from "./document-format/DirectivesOverview";
import { ExercisesVariants } from "./exercises/ExercisesVariants";
import { MusicNotationFlow } from "./music/MusicNotationFlow";
import { PrintCoverSpread } from "./print/PrintCoverSpread";
import { SpecialInksDieCuts } from "./print/SpecialInksDieCuts";
import { InDesignRoundTrip } from "./print/InDesignRoundTrip";
import { CyrillicTypography } from "./cyrillic-layout/CyrillicTypography";
import { CliPipeline } from "./practice/CliPipeline";
import { WebMcpArchitecture } from "./practice/WebMcpArchitecture";
import { SandboxDesignChecks } from "./sandbox/SandboxDesignChecks";
import { IntegrationOverview } from "./integration/IntegrationOverview";
import { GeometryAnchorsMarks } from "./integration/GeometryAnchorsMarks";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const registry: Record<string, React.ComponentType<{ labels: any }>> = {
  CssGapVsEditorial,
  PretextPostextPipeline,
  LayoutProcess,
  SystemArchitecture,
  VdtStructure,
  ConvergenceLoop,
  VerticalRhythm,
  DataFlow,
  ContentModel,
  ReferenceResolution,
  GreedyVsKnuthPlass,
  BadnessCurve,
  FitnessClasses,
  BoxGluePenalty,
  HyphenationExample,
  PageSizes,
  TypographyScale,
  ColumnGutter,
  SpacingScale,
  MarginSystem,
  BlockTypesGallery,
  ListNesting,
  InlineFormatting,
  SandboxLayout,
  SandboxSyncFlow,
  ContributionAreas,
  ContributionWorkflow,
  ChinesePageModels,
  PunctuationPositions,
  PunctuationWidths,
  ArabicSpread,
  BaytLayout,
  YakumonoSpacing,
  BracketPatterns,
  RubyPlacement,
  ComicSplit,
  ComposedPageAnatomy,
  ComposedFrameFlow,
  ComposedSpread,
  HeadersFootersZones,
  PageFlowRules,
  NotesReferencesMap,
  TablePaginationFlow,
  CalloutAnatomy,
  PostextBundleStructure,
  OutputTargetsMatrix,
  DirectivesOverview,
  ExercisesVariants,
  MusicNotationFlow,
  PrintCoverSpread,
  SpecialInksDieCuts,
  InDesignRoundTrip,
  CyrillicTypography,
  CliPipeline,
  WebMcpArchitecture,
  SandboxDesignChecks,
  IntegrationOverview,
  GeometryAnchorsMarks,
};

interface IllustrationProps {
  name: string;
  data: string;
}

export function Illustration({ name, data }: IllustrationProps) {
  const Component = registry[name];
  if (!Component) {
    return <div style={{ padding: "1rem", border: "2px dashed #c00", color: "#c00" }}>Unknown illustration: {name}</div>;
  }
  let labels: unknown;
  try {
    labels = JSON.parse(data);
  } catch (err) {
    return <div style={{ padding: "1rem", border: "2px dashed #c00", color: "#c00" }}>Invalid JSON for {name}: {String(err)}</div>;
  }
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  return <Component labels={labels as any} />;
}
