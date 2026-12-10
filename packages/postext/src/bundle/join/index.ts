// Chapters of another book joined to this one (#1727): the planner the
// Sandbox follows, its application to a bundle's files (the CLI's
// `postext join`), several files gathered into one part, and the chapter
// numbers they all count by.

export { chapterNumbers, chapterFileNumbers } from './numbers.js';
export {
  bookNumbers, partChapters, proposeChoices, proposedPlace, partPlaces, replacedChapter, choiceProblems, broughtResources, resourceClashes, renameProblems,
  withChapterNumber, planPartJoin,
} from './plan.js';
export type { ProposeOptions, PartPlace, PartAction, PartChoice, PartChapterInfo, PartProblem, PartStep, PartJoinPlan, JoinSide } from './plan.js';
export { gatherParts, isMarkdownFileName, fileNameNumber, fileNameTitle, markdownFileText, markdownChapterTitle } from './gather.js';
export type { GatherInput, GatheredPart } from './gather.js';
export { inspectBundleJoin, joinBundleFiles } from './files.js';
export type { JoinBundleOptions, BundleJoinPart, BundleJoinInspection, BundleJoinResult } from './files.js';
export { resourceIdRanges, renameResourceInText, renameResourceInResources, withResourceRenamed, resourcesNamedIn, configPathsNaming } from './refs.js';
export type { ResourceRefChange, ResourceRefFields } from './refs.js';
