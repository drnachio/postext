/**
 * Starter presets (#2432): the settings a kind of document starts from
 * that differ from the book defaults, put under a book's own (the book's
 * settings win). The command line takes one with `--preset NAME`; the
 * Sandbox offers them as designs.
 *
 * `article` (also `whitepaper`, `paper`, `rfc`, `spec`) is for a document
 * of one chapter: a paper, a white paper, an RFC, a specification. Its H1
 * is the document's title, often too long for a running head, so the head
 * prints the document's title (`{title}`, the book's name or its front
 * matter's) on every page and never the chapter's. Paragraphs are set
 * flush, apart by half a line, the one after a heading too
 * (`bodyText.indentAfterHeading: false`). Figures float, untitled images
 * and diagrams included (`markdown.figurePlacement: 'auto'`), and stay on
 * the page that cites them (`layout.floatsAtCitingPage`).
 */

import type { PostextConfig } from '../types.js';
import { DEFAULT_FOOTER_SLOT, DEFAULT_HEADER_SLOT } from '../defaults/structure/headerFooter/defaults.js';
import { mergeConfigLayers } from '../defaults/configLayers.js';

export interface StarterPreset {
  /** `article`: the name `--preset` takes. */
  id: string;
  /** Other names it answers to. */
  aliases: readonly string[];
  /** What it is for, in a line. */
  description: string;
  /** The settings it starts a document with. */
  config: PostextConfig;
}

/** The article's running head: the document's title, right-aligned on
 *  every page, over the default rule. */
function articleHeader(): NonNullable<PostextConfig['header']> {
  const [title, , rule] = DEFAULT_HEADER_SLOT.elements;
  return structuredClone({ elements: [{ ...title!, id: 'title', parity: 'all' as const }, rule!] }) as NonNullable<PostextConfig['header']>;
}

export const STARTER_PRESETS: readonly StarterPreset[] = [
  {
    id: 'article',
    aliases: ['whitepaper', 'white-paper', 'paper', 'rfc', 'spec'],
    description: 'One chapter: a paper, a white paper, an RFC or a specification. The running head prints the document\'s title, not its long H1; paragraphs flush and apart; figures and diagrams float on the page that cites them.',
    config: {
      bodyText: {
        indentAfterHeading: false,
        firstLineIndent: { value: 0, unit: 'em' },
        paragraphSpacing: { value: 0.5, unit: 'em' },
      },
      layout: { floatsAtCitingPage: true },
      markdown: { figurePlacement: 'auto' },
      header: articleHeader(),
      footer: structuredClone(DEFAULT_FOOTER_SLOT) as NonNullable<PostextConfig['footer']>,
    },
  },
];

/** The starter preset `name` names (its id or an alias, any case). */
export function starterPresetFor(name: string): StarterPreset | undefined {
  const n = name.trim().toLowerCase();
  return STARTER_PRESETS.find((p) => p.id === n || p.aliases.includes(n));
}

/** `config` started from `preset`: the preset's settings under the
 *  book's, which win field by field. */
export function withStarterPreset(config: PostextConfig, preset: StarterPreset): PostextConfig {
  return mergeConfigLayers(structuredClone(preset.config), config as never);
}
