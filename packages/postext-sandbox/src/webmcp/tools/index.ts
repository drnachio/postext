import type { SandboxToolHost } from '../host.js';
import type { WebMcpTool } from '../modelContext.js';
import { guardTakeOutTools } from '../takeOutTools.js';
import { bookTools } from './book.js';
import { chapterStyleTools } from './chapterStyles.js';
import { checkTools } from './checks.js';
import { findTextTools } from './findText.js';
import { comicTools } from './comics.js';
import { configTools } from './config.js';
import { coverTools } from './cover/coverTools.js';
import { designItemTools } from './designItems.js';
import { designTools } from './designs.js';
import { editionCheckTools } from './editionChecks.js';
import { historyTools } from './history.js';
import { idmlTools } from './exchange/idml.js';
import { frameStyleTools } from './frameStyles.js';
import { moduleTools } from './modules.js';
import { labelTools } from './labels.js';
import { answerTools, libraryTools } from './library.js';
import { pageTools } from './pages.js';
import { resourceTools } from './resources.js';
import { viewTools } from './view.js';
import { viewerCommandTools } from './viewerCommands.js';
import { wordTools } from './exchange/word.js';
import { partTools } from './exchange/parts.js';
import { wordEditTools } from './exchange/wordEdits.js';

/** Every tool the Sandbox hands an agent, in the order an agent meets
 *  them: what is open, the pages, the text, the design, how it is shown,
 *  resources and fonts, comic pages, the books and their files, the checks.
 *  None takes out a book that may not leave the tab (takeOutTools.ts). */
export function createSandboxTools(host: SandboxToolHost): WebMcpTool[] {
  const [getState, ...text] = bookTools(host);
  return guardTakeOutTools([
    getState!,
    ...pageTools(host),
    ...text,
    ...findTextTools(host),
    ...configTools(host),
    ...chapterStyleTools(host),
    ...designItemTools(host),
    ...designTools(host),
    ...historyTools(host),
    ...frameStyleTools(host),
    ...moduleTools(host),
    ...labelTools(host),
    ...viewTools(host),
    ...viewerCommandTools(host),
    ...resourceTools(host),
    ...coverTools(host),
    ...comicTools(host),
    ...libraryTools(host),
    ...wordTools(host),
    ...partTools(host),
    ...wordEditTools(host),
    ...idmlTools(host),
    ...answerTools(host),
    ...checkTools(host),
    ...editionCheckTools(host),
  ], () => host.store.getSnapshot().activeProjectId);
}
