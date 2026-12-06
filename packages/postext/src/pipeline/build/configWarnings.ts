// The config warnings of a build, kept from the build before (#1792).
//
// They read the configuration, the anchors of the resources and four
// members of the front matter, none of which a keystroke changes; walking
// the configuration for them took up to a third of a build of a few
// paragraphs. A build whose three readings match the ones before takes
// the warnings found then.
import { collectConfigWarnings } from '../../checks/configWarnings.js';
import type { ConfigWarning } from '../../vdt.js';
import type { DocumentMetadata, PostextConfig, Resource } from '../../types.js';
import { knownConfigFingerprint } from '../config.js';

interface Kept {
  /** The configuration's text when the warnings were found
   *  (`validateConfigCache` renews it at the start of every build). */
  config: string;
  anchors: string;
  metadata: string;
  warnings: ConfigWarning[];
}

const kept = new WeakMap<PostextConfig, Kept>();

/** What the checks read of the resources: their anchors, by resource. */
function anchorsRead(resources: readonly Resource[] | undefined): string {
  if (!resources?.some((r) => r.anchors)) return '';
  return JSON.stringify(resources.map((r) => (r.anchors ? [r.id, r.anchors] : 0)));
}

/** What they read of the front matter. */
function metadataRead(metadata: DocumentMetadata | undefined): string {
  if (!metadata) return '';
  return JSON.stringify([metadata.title, metadata.subtitle, metadata.author, metadata.publisher]) ?? '';
}

/** `collectConfigWarnings` for a build of `config`. `read`: the build
 *  compared this configuration with its text at its start
 *  (`validateConfigCache`), so that text is the one it has now; any other
 *  configuration is walked. */
export function buildConfigWarnings(config: PostextConfig | undefined, resources: readonly Resource[] | undefined, metadata: DocumentMetadata | undefined, read: boolean): ConfigWarning[] {
  if (!config) return [];
  const text = read ? knownConfigFingerprint(config) : undefined;
  if (text === undefined) return collectConfigWarnings(config, { resources, metadata });
  const anchors = anchorsRead(resources);
  const front = metadataRead(metadata);
  const before = kept.get(config);
  if (before && before.config === text && before.anchors === anchors && before.metadata === front) return before.warnings.slice();
  const warnings = collectConfigWarnings(config, { resources, metadata });
  kept.set(config, { config: text, anchors, metadata: front, warnings });
  return warnings.slice();
}
