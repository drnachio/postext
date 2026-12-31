// Static map of the settings: the groups a reader browses (each a page in
// the Design panel, named in editorial words), the sections inside each and
// the config keys every section edits. Pure — the components that render
// each section are wired up in ConfigPanel so this stays testable.

import type { PostextConfig } from 'postext';
import type { SandboxLabels } from '../../types/labels.js';

export type SettingsGroupId =
  | 'page'
  | 'writing'
  | 'colors'
  | 'text'
  | 'composition'
  | 'headings'
  | 'lists'
  | 'figures'
  | 'callouts'
  | 'exercises'
  | 'comics'
  | 'running'
  | 'parts'
  | 'output'
  | 'folio'
  | 'cover'
  | 'advanced';

export type SettingsSectionId =
  | 'page'
  | 'layout'
  | 'writing'
  | 'color-palette'
  | 'contrast'
  | 'headerFooter'
  | 'parts'
  | 'bodyText'
  | 'composition'
  | 'headings'
  | 'headingStyles'
  | 'toc'
  | 'index'
  | 'glossary'
  | 'paragraphStyles'
  | 'chipStyles'
  | 'characterStyles'
  | 'markStyles'
  | 'codeStyle'
  | 'unordered-lists'
  | 'ordered-lists'
  | 'math'
  | 'mathReading'
  | 'footnotes'
  | 'links'
  | 'lineNumbers'
  | 'crossRefs'
  | 'citations'
  | 'markdown'
  | 'conditions'
  | 'variables'
  | 'cjk'
  | 'resource-types'
  | 'captionStyle'
  | 'tableStyle'
  | 'tableStyles'
  | 'diagrams'
  | 'diagramClasses'
  | 'diagramThemes'
  | 'diagramStyle'
  | 'scoreStyle'
  | 'scoreStyles'
  | 'labelStyles'
  | 'videoStyle'
  | 'calloutStyles'
  | 'frameStyles'
  | 'frameLooks'
  | 'exerciseStyles'
  | 'exercises'
  | 'comicsPanels'
  | 'comicsPanelStyles'
  | 'comicsLettering'
  | 'comicsBalloonStyles'
  | 'comicsCast'
  | 'pageTemplates'
  | 'dieCuts'
  | 'modules'
  | 'htmlViewer'
  | 'canvasViewer'
  | 'folio'
  | 'cover'
  | 'pdfGeneration'
  | 'epubGeneration'
  | 'braille'
  | 'print'
  | 'debug'
  | 'warnings'
  | 'checks';

export interface SettingsGroup {
  id: SettingsGroupId;
  labelKey: keyof SandboxLabels;
  /** One sentence saying what the group controls, in plain words. */
  descriptionKey: keyof SandboxLabels;
}

export interface SettingsSectionEntry {
  id: SettingsSectionId;
  group: SettingsGroupId;
  labelKey: keyof SandboxLabels;
  /** Top-level config keys the section writes (for override counting). */
  configKeys: (keyof PostextConfig)[];
}

/** Browsing order: the page first, then the writing system (the direction
 *  of the lines decides page progression, margins and column order), then
 *  the text on the page from the body out (exercises and comic pages
 *  after the boxes),
 *  then what repeats on every page, then output. */
export const SETTINGS_GROUPS: readonly SettingsGroup[] = [
  { id: 'page', labelKey: 'settingsGroupPage', descriptionKey: 'settingsGroupPageDescription' },
  { id: 'writing', labelKey: 'settingsGroupWriting', descriptionKey: 'settingsGroupWritingDescription' },
  { id: 'colors', labelKey: 'settingsGroupColors', descriptionKey: 'settingsGroupColorsDescription' },
  { id: 'text', labelKey: 'settingsGroupText', descriptionKey: 'settingsGroupTextDescription' },
  // A typesetting tradition's rules (#1540): the design part `composition`.
  { id: 'composition', labelKey: 'settingsGroupComposition', descriptionKey: 'settingsGroupCompositionDescription' },
  { id: 'headings', labelKey: 'settingsGroupHeadings', descriptionKey: 'settingsGroupHeadingsDescription' },
  { id: 'lists', labelKey: 'settingsGroupLists', descriptionKey: 'settingsGroupListsDescription' },
  { id: 'figures', labelKey: 'settingsGroupFigures', descriptionKey: 'settingsGroupFiguresDescription' },
  { id: 'callouts', labelKey: 'settingsGroupCallouts', descriptionKey: 'settingsGroupCalloutsDescription' },
  { id: 'exercises', labelKey: 'settingsGroupExercises', descriptionKey: 'settingsGroupExercisesDescription' },
  { id: 'comics', labelKey: 'settingsGroupComics', descriptionKey: 'settingsGroupComicsDescription' },
  { id: 'running', labelKey: 'settingsGroupRunning', descriptionKey: 'settingsGroupRunningDescription' },
  { id: 'parts', labelKey: 'settingsGroupParts', descriptionKey: 'settingsGroupPartsDescription' },
  { id: 'output', labelKey: 'settingsGroupOutput', descriptionKey: 'settingsGroupOutputDescription' },
  { id: 'folio', labelKey: 'settingsGroupFolio', descriptionKey: 'settingsGroupFolioDescription' },
  // The design's cover part (#1667): what every version's cover shares.
  { id: 'cover', labelKey: 'settingsGroupCover', descriptionKey: 'settingsGroupCoverDescription' },
  { id: 'advanced', labelKey: 'settingsGroupAdvanced', descriptionKey: 'settingsGroupAdvancedDescription' },
];

export type SettingsClusterId = 'book' | 'text' | 'elements' | 'structure' | 'output';

export interface SettingsCluster {
  id: SettingsClusterId;
  labelKey: keyof SandboxLabels;
  groups: readonly SettingsGroupId[];
}

/** The groups by stage of the work, as the overview and the group switcher
 *  list them: what the book is (its page, its writing system, its colours),
 *  the text, the elements set in it, what repeats or divides the book, and
 *  what leaves the Sandbox. Every group is in exactly one cluster. */
export const SETTINGS_CLUSTERS: readonly SettingsCluster[] = [
  { id: 'book', labelKey: 'settingsClusterBook', groups: ['page', 'writing', 'colors'] },
  { id: 'text', labelKey: 'settingsClusterText', groups: ['text', 'composition', 'headings', 'lists'] },
  { id: 'elements', labelKey: 'settingsClusterElements', groups: ['figures', 'callouts', 'exercises', 'comics'] },
  { id: 'structure', labelKey: 'settingsClusterStructure', groups: ['running', 'parts', 'cover'] },
  { id: 'output', labelKey: 'settingsClusterOutput', groups: ['output', 'folio', 'advanced'] },
];

export function settingsGroup(id: SettingsGroupId): SettingsGroup {
  return SETTINGS_GROUPS.find((g) => g.id === id)!;
}

export const SETTINGS_SECTIONS: readonly SettingsSectionEntry[] = [
  { id: 'page', group: 'page', labelKey: 'page', configKeys: ['page'] },
  { id: 'layout', group: 'page', labelKey: 'layout', configKeys: ['layout'] },
  // Composed pages (#863): the page templates a `::::page{template}` fence sets.
  { id: 'pageTemplates', group: 'page', labelKey: 'pageTemplatesSection', configKeys: ['pageTemplates'] },
  // The module library (#1065): the templates a page stacks with :::module.
  { id: 'modules', group: 'page', labelKey: 'modulesSection', configKeys: ['pageTemplates'] },
  // Die-cuts (#1565, #1570): holes, rounded corners, a shaped book.
  { id: 'dieCuts', group: 'page', labelKey: 'dieCutsSection', configKeys: ['dieCuts'] },
  // Language and direction: `locale`, `layout.writingMode`, `page.binding`
  // (see `sectionHasOverrides` for the two nested keys).
  { id: 'writing', group: 'writing', labelKey: 'writingSection', configKeys: ['locale', 'layout', 'page'] },
  { id: 'cjk', group: 'writing', labelKey: 'cjkSection', configKeys: ['cjk'] },
  { id: 'color-palette', group: 'colors', labelKey: 'colorPalette', configKeys: ['colorPalette'] },
  { id: 'contrast', group: 'colors', labelKey: 'contrastSection', configKeys: ['contrast'] },
  { id: 'bodyText', group: 'text', labelKey: 'bodyText', configKeys: ['bodyText', 'symbolFont'] },
  { id: 'paragraphStyles', group: 'text', labelKey: 'paragraphStylesSection', configKeys: ['paragraphStyles'] },
  { id: 'chipStyles', group: 'text', labelKey: 'chipStylesSection', configKeys: ['chipStyles'] },
  { id: 'characterStyles', group: 'text', labelKey: 'characterStylesSection', configKeys: ['characterStyles'] },
  { id: 'markStyles', group: 'text', labelKey: 'markStylesSection', configKeys: ['markStyles'] },
  { id: 'codeStyle', group: 'text', labelKey: 'codeStyleSection', configKeys: ['codeStyle'] },
  { id: 'math', group: 'text', labelKey: 'mathSection', configKeys: ['math'] },
  // What a screen reader and a braille display get from a formula (#1978):
  // read only, from `math` and `braille`.
  { id: 'mathReading', group: 'text', labelKey: 'mathReadingSection', configKeys: ['math'] },
  { id: 'footnotes', group: 'text', labelKey: 'footnotesSection', configKeys: ['footnotes'] },
  // External links in print (#1302): the address, a note or a QR code.
  { id: 'links', group: 'text', labelKey: 'linksSection', configKeys: ['links'] },
  { id: 'lineNumbers', group: 'text', labelKey: 'lineNumbersSection', configKeys: ['lineNumbers'] },
  { id: 'citations', group: 'text', labelKey: 'citationsSection', configKeys: ['citations'] },
  // Which Markdown the book is read in (#1950): GitHub-flavoured or Postext's own.
  { id: 'markdown', group: 'text', labelKey: 'markdownSection', configKeys: ['markdown'] },
  // The versions of a book (#1960): its axes, variants and active version,
  // and the variables `:var{name}` prints.
  { id: 'conditions', group: 'text', labelKey: 'conditionsSection', configKeys: ['conditions'] },
  { id: 'variables', group: 'text', labelKey: 'variablesSection', configKeys: ['variables'] },
  // The composition rules inside `bodyText` (see `sectionHasOverrides`).
  { id: 'composition', group: 'composition', labelKey: 'compositionSection', configKeys: ['bodyText', 'typography'] },
  { id: 'headings', group: 'headings', labelKey: 'headings', configKeys: ['headings'] },
  { id: 'headingStyles', group: 'headings', labelKey: 'headingStylesSection', configKeys: ['headingStyles'] },
  { id: 'toc', group: 'headings', labelKey: 'tocSection', configKeys: ['toc'] },
  { id: 'index', group: 'headings', labelKey: 'indexSection', configKeys: ['index'] },
  // Glossaries, abbreviations and symbols (#1961): how uses read, the lists.
  { id: 'glossary', group: 'headings', labelKey: 'glossarySection', configKeys: ['glossary'] },
  { id: 'crossRefs', group: 'headings', labelKey: 'crossRefsSection', configKeys: ['crossRefs'] },
  { id: 'unordered-lists', group: 'lists', labelKey: 'unorderedLists', configKeys: ['unorderedLists'] },
  { id: 'ordered-lists', group: 'lists', labelKey: 'orderedLists', configKeys: ['orderedLists'] },
  { id: 'resource-types', group: 'figures', labelKey: 'resourceTypesSection', configKeys: ['resourceTypes', 'numbering'] },
  { id: 'captionStyle', group: 'figures', labelKey: 'captionStyleSection', configKeys: ['captionStyle'] },
  { id: 'tableStyle', group: 'figures', labelKey: 'tableStyleSection', configKeys: ['tableStyle'] },
  { id: 'tableStyles', group: 'figures', labelKey: 'tableStylesSection', configKeys: ['tableStyles'] },
  // Diagrams written as code (#1958): settings and look, classes, themes.
  { id: 'diagrams', group: 'figures', labelKey: 'diagramsSection', configKeys: ['diagrams'] },
  { id: 'diagramClasses', group: 'figures', labelKey: 'diagramClassesSection', configKeys: ['diagrams'] },
  { id: 'diagramThemes', group: 'figures', labelKey: 'diagramThemesSection', configKeys: ['diagramThemes'] },
  { id: 'diagramStyle', group: 'figures', labelKey: 'diagramStyleSection', configKeys: ['diagramStyle'] },
  { id: 'scoreStyle', group: 'figures', labelKey: 'scoreStyleSection', configKeys: ['scoreStyle'] },
  { id: 'scoreStyles', group: 'figures', labelKey: 'scoreStylesSection', configKeys: ['scoreStyles'] },
  { id: 'videoStyle', group: 'figures', labelKey: 'videoStyleSection', configKeys: ['videoStyle'] },
  // Label styles (#969): the looks of the labels set on a picture.
  { id: 'labelStyles', group: 'figures', labelKey: 'labelStylesSection', configKeys: ['labelStyles'] },
  { id: 'calloutStyles', group: 'callouts', labelKey: 'calloutStylesSection', configKeys: ['calloutStyles'] },
  // The same styles as a library (#873): where each is used, merges.
  { id: 'frameStyles', group: 'callouts', labelKey: 'frameStylesSection', configKeys: ['calloutStyles'] },
  // Named frame looks (#1089): colours a :::frame piece wears with look="…".
  { id: 'frameLooks', group: 'callouts', labelKey: 'frameLooksSection', configKeys: ['frameLooks'] },
  // Exercises (#1226): the styles a `:::exercise` fence picks, and the
  // book's settings (edition, solutions, the digital outputs).
  { id: 'exerciseStyles', group: 'exercises', labelKey: 'exerciseStylesSection', configKeys: ['exerciseStyles'] },
  { id: 'exercises', group: 'exercises', labelKey: 'exercisesSection', configKeys: ['exercises'] },
  // Comic pages (`:::page`): every section edits a part of `comics` (see
  // `sectionHasOverrides`).
  { id: 'comicsPanels', group: 'comics', labelKey: 'comicsPanelsSection', configKeys: ['comics'] },
  { id: 'comicsPanelStyles', group: 'comics', labelKey: 'comicsPanelStylesSection', configKeys: ['comics'] },
  { id: 'comicsLettering', group: 'comics', labelKey: 'comicsLetteringSection', configKeys: ['comics'] },
  { id: 'comicsBalloonStyles', group: 'comics', labelKey: 'comicsBalloonStylesSection', configKeys: ['comics'] },
  { id: 'comicsCast', group: 'comics', labelKey: 'comicsCastSection', configKeys: ['comics'] },
  { id: 'headerFooter', group: 'running', labelKey: 'headerFooter', configKeys: ['header', 'footer'] },
  { id: 'parts', group: 'parts', labelKey: 'parts', configKeys: ['parts'] },
  // Print preparation: `print`, and the crop marks under `page.cutLines`
  // (see `sectionHasOverrides`).
  { id: 'print', group: 'output', labelKey: 'printSection', configKeys: ['print', 'page'] },
  { id: 'pdfGeneration', group: 'output', labelKey: 'pdfGenerationSection', configKeys: ['pdfGeneration'] },
  // Pictures made lighter for the EPUB and its weight report (#1882).
  { id: 'epubGeneration', group: 'output', labelKey: 'epubGenerationSection', configKeys: ['epubGeneration'] },
  // The braille edition: code, grade, page size, formulas (#1977).
  { id: 'braille', group: 'output', labelKey: 'brailleSection', configKeys: ['braille'] },
  { id: 'htmlViewer', group: 'output', labelKey: 'htmlViewer', configKeys: ['htmlViewer'] },
  // The space between the pages in the Canvas (#1002).
  { id: 'canvasViewer', group: 'output', labelKey: 'canvasViewerSection', configKeys: ['canvasViewer'] },
  { id: 'folio', group: 'folio', labelKey: 'folioSection', configKeys: ['folio'] },
  { id: 'cover', group: 'cover', labelKey: 'coverDesignSection', configKeys: ['cover'] },
  { id: 'debug', group: 'advanced', labelKey: 'debug', configKeys: ['debug', 'page'] },
  { id: 'warnings', group: 'advanced', labelKey: 'warnings', configKeys: ['debug'] },
  // The checks of the configuration itself (#849).
  { id: 'checks', group: 'advanced', labelKey: 'checksSection', configKeys: ['checks'] },
];

export function sectionsInGroup(group: SettingsGroupId): SettingsSectionEntry[] {
  return SETTINGS_SECTIONS.filter((s) => s.group === group);
}

export function isSettingsGroupId(v: unknown): v is SettingsGroupId {
  return SETTINGS_GROUPS.some((g) => g.id === v);
}

export function groupOfSection(section: SettingsSectionId): SettingsGroupId {
  return SETTINGS_SECTIONS.find((s) => s.id === section)!.group;
}
