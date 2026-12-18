/**
 * postext/schema (#2428): the JSON Schema of a Postext configuration,
 * generated from the engine's types, and the effective configuration (every
 * default filled in) that `postext config --effective` and the Sandbox's
 * `sandbox_get_config` print.
 *
 * @module
 */
import { CONFIG_SCHEMA, CONFIG_SCHEMA_VERSION } from './configSchema.generated.js';

export { CONFIG_SCHEMA, CONFIG_SCHEMA_VERSION };
export { CONFIG_SECTIONS, effectiveConfig, type ConfigSection, type EffectiveConfigOptions } from './effective.js';

/** Where postext.dev serves the schema: the latest, or a configVersion's. */
export function configSchemaUrl(configVersion?: number): string {
  return `https://postext.dev/schemas/postext-config${configVersion === undefined ? '' : `.v${configVersion}`}.schema.json`;
}
