// Chapter-free numbers for articles (#2007): figures, tables and the other
// resource types a book numbers by chapter ("Figure 2.3") count 1, 2, 3
// through a journal article. `numbering.scope` says which: `'auto'` reads
// the first chapter's front matter, and a configuration it turns to the
// document's count carries `scope: 'document'`, which the resource types
// then follow wherever they are read (`effectiveResourceTypes`).

import type { DocumentMetadata, LayoutContinuation, NumberingScope, PostextConfig, ResourceType } from '../../types.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';

/** The scope a configuration asks for: `'auto'` when it says none, or
 *  one the engine does not know. */
export function numberingScopeOf(config: PostextConfig | undefined): NumberingScope {
  const scope = config?.numbering?.scope;
  return scope === 'chapter' || scope === 'document' ? scope : 'auto';
}

/** Whether a front matter is an article's: it has an `article` key. */
function isArticle(metadata: Readonly<Record<string, unknown>> | undefined): boolean {
  const a = metadata?.article;
  return a !== undefined && a !== null && a !== false;
}

// The last text asked about: a build asks for the same chapter many times.
let lastText: string | undefined;
let lastArticle = false;

/** Whether `markdown` opens with the front matter of an article. */
export function opensArticle(markdown: string): boolean {
  if (!markdown.startsWith('---') && !markdown.startsWith('﻿---')) return false;
  if (markdown === lastText) return lastArticle;
  const article = isArticle(extractFrontmatter(markdown).metadata as Record<string, unknown> | undefined);
  lastText = markdown;
  lastArticle = article;
  return article;
}

const scoped = new WeakMap<PostextConfig, PostextConfig>();

/**
 * The configuration a chapter is numbered with: `config` itself, unless
 * its scope is `'auto'` and the document is an article — the chapter's own
 * front matter (`markdown`), the book's (`metadata`, the first chapter's
 * front matter a host hands over) or the chapters before it
 * (`before.numberingScope`) have `article` — when it comes back with
 * `numbering.scope: 'document'`. The same object for the same
 * configuration, so the caches keyed on configurations keep hitting. A
 * book that is no article gets its own configuration back, untouched.
 */
export function numberingConfigOf(
  config: PostextConfig,
  markdown: string,
  metadata?: DocumentMetadata | Readonly<Record<string, unknown>>,
  before?: Pick<LayoutContinuation, 'numberingScope'>,
): PostextConfig {
  if (numberingScopeOf(config) !== 'auto') return config;
  const article = before?.numberingScope === 'document' || isArticle(metadata as Record<string, unknown> | undefined) || opensArticle(markdown);
  if (!article) return config;
  let out = scoped.get(config);
  if (!out) {
    out = { ...config, numbering: { ...config.numbering, scope: 'document' } };
    scoped.set(config, out);
  }
  return out;
}

/** Whether a configuration counts its resources through the document. */
export function numbersThroughDocument(config: PostextConfig | undefined): boolean {
  return numberingScopeOf(config) === 'document';
}

/** The built-in chapter numbering a type may still have: `{h1}.{n}`, or
 *  `{h1}-{n}` in Chinese, Japanese and Arabic, reset on every `h1`. */
function chapterNumbered(type: ResourceType): boolean {
  return type.resetOn === 'h1' && (type.numberingTemplate === '{h1}.{n}' || type.numberingTemplate === '{h1}-{n}');
}

const documentTypes = new WeakMap<readonly ResourceType[], ResourceType[]>();

/** `types` counted through the document: each type still numbered by
 *  chapter the built-in way numbers `{n}` and never resets; a type
 *  numbered any other way keeps its numbering. The same array comes back
 *  for the same list, and the list itself when no type changes. */
export function documentNumberedTypes(types: ResourceType[]): ResourceType[] {
  const hit = documentTypes.get(types);
  if (hit) return hit;
  const out = types.some(chapterNumbered)
    ? types.map((t) => (chapterNumbered(t) ? { ...t, numberingTemplate: '{n}', resetOn: 'never' as const } : t))
    : types;
  documentTypes.set(types, out);
  return out;
}
