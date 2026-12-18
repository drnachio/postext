import { CONFIG_SECTIONS, effectiveConfig, type PostextConfig } from 'postext';
import { CONFIG_SCHEMA } from 'postext/schema';
import { UsageError } from '../args';
import { applyConditionOptions, bookVariant } from '../conditions';
import type { CommandContext } from '../context';
import { applySet, loadBook, readConfigFile } from '../input';
import { byteLength, writeOut } from '../io';

/** `postext config` (#2428): the JSON Schema of a configuration, or what a
 *  book's configuration (or a --config file, or none) comes to with every
 *  default filled in — the same sections and shapes the Sandbox's
 *  sandbox_get_config gives with `effective: true`. */
export default async function config(ctx: CommandContext): Promise<void> {
  const { opts, reporter, inputs } = ctx;
  const schema = opts.flag('json-schema') === true;
  const effective = opts.flag('effective') === true;
  if (schema === effective) throw new UsageError('Give --json-schema (the schema of a configuration) or --effective (a configuration with its defaults filled in)');
  const section = opts.string('section');
  let value: unknown;
  if (schema) {
    if (inputs.length > 0) throw new UsageError('--json-schema reads no book: it is the same for every configuration');
    value = section ? sectionSchema(section) : CONFIG_SCHEMA;
  } else {
    const { effective: resolved, locale } = await effectiveOf(ctx);
    value = section ? settingAt(resolved, section) : resolved;
    if (locale) reporter.data.locale = locale;
  }
  const text = `${JSON.stringify(value, null, 2)}\n`;
  const out = opts.string('out');
  if (out && out !== '-') {
    await writeOut(out, text);
    reporter.output({ kind: 'json', path: out, bytes: byteLength(text) });
  } else if (reporter.json) reporter.data[schema ? 'schema' : 'effective'] = value;
  else await writeOut('-', text);
  if (section) reporter.data.section = section;
}

/** The configuration a run would lay the book out with: the book's
 *  (its language's layer, --design, --config, --set, the version), or
 *  with no book a --config file and --set over the defaults. */
async function effectiveOf(ctx: CommandContext): Promise<{ effective: Record<string, unknown>; locale?: string }> {
  const { opts, reporter, inputs } = ctx;
  if (inputs.length > 0) {
    const book = await loadBook(inputs, opts, reporter);
    return { effective: effectiveConfig(book.config, { locale: book.locale, resources: book.resources }), locale: book.locale };
  }
  const path = opts.string('config');
  let config: PostextConfig = path ? readConfigFile(path) : {};
  const sets = opts.list('set');
  if (sets.length > 0) config = applySet(config, sets);
  config = applyConditionOptions(config, bookVariant(opts.string('variant'), config), opts.list('when'), opts.list('var'));
  const locale = config.locale ?? opts.string('locale');
  return { effective: effectiveConfig(config, locale ? { locale } : {}), ...(locale ? { locale } : {}) };
}

const sectionsText = () => CONFIG_SECTIONS.join(', ');

/** A section, or a setting inside one (`diagrams.font`, `headings.levels`). */
function settingAt(effective: Record<string, unknown>, path: string): unknown {
  const steps = path.split('.').filter(Boolean);
  if (!(CONFIG_SECTIONS as readonly string[]).includes(steps[0] ?? '')) throw new UsageError(`"${steps[0] ?? path}" is not a section of the configuration. The sections: ${sectionsText()}`);
  let at: unknown = effective;
  for (const [i, step] of steps.entries()) {
    if (at === null || typeof at !== 'object') at = undefined;
    else at = (at as Record<string, unknown>)[step];
    if (at === undefined) {
      const parent = steps.slice(0, i).reduce<unknown>((o, k) => (o as Record<string, unknown>)[k], effective);
      const keys = parent && typeof parent === 'object' ? Object.keys(parent as object) : [];
      throw new UsageError(`Nothing is resolved at ${steps.slice(0, i + 1).join('.')}${keys.length ? `. The settings of ${steps.slice(0, i).join('.')}: ${keys.join(', ')}` : ''}`);
    }
  }
  return at;
}

/** The schema of one section: the section's own schema, with only the
 *  definitions it uses. */
function sectionSchema(section: string): Record<string, unknown> {
  const properties = CONFIG_SCHEMA.properties as Record<string, Record<string, unknown>>;
  if (!(CONFIG_SECTIONS as readonly string[]).includes(section) || !properties[section]) throw new UsageError(`"${section}" is not a section of the configuration. The sections: ${sectionsText()}`);
  const defs = CONFIG_SCHEMA.$defs as Record<string, unknown>;
  const used: Record<string, unknown> = {};
  const visit = (node: unknown): void => {
    if (Array.isArray(node)) node.forEach(visit);
    else if (node && typeof node === 'object') {
      for (const [key, value] of Object.entries(node)) {
        if (key === '$ref' && typeof value === 'string' && value.startsWith('#/$defs/')) {
          const name = value.slice('#/$defs/'.length);
          if (!(name in used)) {
            used[name] = defs[name];
            visit(defs[name]);
          }
        } else visit(value);
      }
    }
  };
  const own = properties[section]!;
  visit(own);
  return {
    $schema: CONFIG_SCHEMA.$schema,
    title: `Postext configuration: ${section}`,
    'x-postext-configVersion': CONFIG_SCHEMA['x-postext-configVersion'],
    ...own,
    $defs: Object.fromEntries(Object.entries(used).sort(([a], [b]) => (a < b ? -1 : 1))),
  };
}
