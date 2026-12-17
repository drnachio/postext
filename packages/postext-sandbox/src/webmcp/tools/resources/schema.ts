// The pieces the resource tools' input schemas and replies are built from:
// sizes, table rows, resource types, the placement schema and settings
// naming (#1276: split out of resources.ts).
import { type Resource, type TableModel, type ResourceType, type ResourcePin, MAX_PIN_PAGE_OFFSET, defaultResourceTypes, type ResourcePlacement, type PostextConfig, primaryFontFamily, type CustomFontVariant, type DiagramInput, type PrintImageColorConfig, type ResourceContour, type Dimension, type DimensionUnit } from 'postext';
import type { SandboxState } from '../../../context/SandboxContext.js';
import { placementWith } from '../../../panels/resources/resourceEdits.js';
import { cleanPinInput, pinProblem } from '../../../panels/resources/pinEdits.js';
import { type JsonSchema, ToolError } from '../../modelContext.js';

export const sizeOf = (r: Resource): { width: number; height: number } | null => {
  const from = r.bitmap ?? r.svg ?? r.video;
  return from?.width && from?.height ? { width: from.width, height: from.height } : null;
};

export const tableRows = (model: TableModel): string[][] => model.rows.map((row) => row.map((cell) => cell.content));

/** The resource types of the book, as the Resources panel lists them. */
export const typesOf = (s: SandboxState): ResourceType[] => s.config.resourceTypes ?? defaultResourceTypes(s.locale);

/** `value` without the members set to `undefined`. */
export function defined<T extends object>(value: T): T {
  const out = { ...value };
  for (const key of Object.keys(out) as (keyof T)[]) if (out[key] === undefined) delete out[key];
  return out;
}

const nullable = (schema: JsonSchema): JsonSchema => ({
  ...schema,
  type: [...(typeof schema.type === 'string' ? [schema.type] : schema.type ?? []), 'null'],
  ...(schema.enum ? { enum: [...schema.enum, null] } : {}),
});

/** The units a width length is read in (#1461). */
const WIDTH_UNITS: readonly string[] = ['mm', 'cm', 'in', 'pt'];

export const PLACEMENT_SCHEMA: JsonSchema = {
  type: 'object',
  description: 'Where it goes on the page, merged into its placement key by key. A key set to null goes back to its resource type\'s default.',
  properties: {
    position: nullable({ type: 'string', enum: ['auto', 'top', 'bottom', 'here', 'paragraph'], description: 'A float at the head or the foot of a page or column near its first reference (auto lets the layout choose); here: set in the text where its ::resource line stands; paragraph: set in the text right after the paragraph that first cites it with :ref, no ::resource line needed (after the outermost box or group the citation stands in, after the paragraph a citing heading opens, after the rest of a list; a citation in a footnote does not count).' }),
    span: nullable({ type: 'string', enum: ['column', 'page', 'side'], description: 'A float as wide as its column, as the page, or in the side column of a column-and-a-half layout.' }),
    rotate: nullable({ type: 'string', enum: ['none', 'ccw', 'cw'], description: 'Turned a quarter turn on a page of its own (a landscape table in a portrait book).' }),
    width: nullable({ type: ['number', 'object'], description: 'How wide it is set: the share of its slot (column, columns, page or side column) it takes, above 0 and up to 1; or a length { value, unit } in mm, cm, in or pt, measured against the slot it lands in (as wide as the slot or wider takes the whole slot).' }),
    align: nullable({ type: 'string', enum: ['left', 'center', 'right', 'start', 'end'], description: 'Where a resource narrower than its slot sits.' }),
    columns: nullable({ type: 'integer', minimum: 1, description: 'How many adjacent columns a column float takes.' }),
    citingPage: nullable({ type: 'boolean', description: 'Head the page or column where the line that first cites it lands.' }),
    captionSide: nullable({ type: ['boolean', 'string'], enum: [true, false, 'inside'], description: 'Set the caption beside it: true puts it in the side column of a column-and-a-half layout; "inside" sets it beside a picture within the picture\'s own slot, the picture taking width of the slot (0.5 by default).' }),
    wrap: nullable({ type: 'string', enum: ['none', 'left', 'right', 'start', 'end', 'contour'], description: 'Run the text beside it, at this side of its column; "contour" runs it round the picture\'s own shape (its alpha channel, or a polygon in the record\'s contour.points, set through fields), at the side its align names.' }),
    wrapGap: nullable({ type: 'object', description: 'The space between it and the text beside it, as { value, unit }.' }),
    shrink: nullable({ type: 'string', enum: ['never', 'page', 'slot'], description: 'Scale a floated picture down to the room of its slot instead of moving it on.' }),
    minScale: nullable({ type: 'number', description: 'The smallest scale shrink sets it at, above 0 and up to 1.' }),
    plate: nullable({ type: ['boolean', 'string'], enum: [true, false, 'content', 'trim', 'bleed'], description: 'A full-page plate (pictures and video posters): alone on a page of its own, as large as the content area holds with its caption ("content" or true), or covering the page to the trim or the bleed, cropped about its centre. false turns off a plate its resource type sets.' }),
    captionMeasure: nullable({ type: 'string', enum: ['slot', 'body'], description: 'A narrower picture\'s caption at the slot\'s measure, or as wide as the picture.' }),
    pin: nullable({
      type: 'object',
      description: `Not recommended: a float set by hand, as dragging it in the canvas does. Postext places floats by rules and places them again when the text, the page size, the columns or the edition's language change; a pin names a page, a column and a slot of one layout, so it can stop holding or mean something else. Prefer position top/bottom, citingPage, keep-together boxes and shrink. page: pages after the one that first cites the float, 0 to ${MAX_PIN_PAGE_OFFSET}; column: the text column counted from 0 in reading order (left out: any); slot: top or bottom of that column (of the page, for a page-wide float). The pinned slot is tried first, then the page's usual slots, then later pages as usual; a pin the layout cannot follow is reported (floatPinMissed). Only for a float to a column or across the page, upright, not a plate. null: back to automatic.`,
      properties: {
        page: { type: 'integer', minimum: 0, maximum: MAX_PIN_PAGE_OFFSET },
        column: { type: 'integer', minimum: 0 },
        slot: { type: 'string', enum: ['top', 'bottom'] },
      },
      required: ['page', 'slot'],
      additionalProperties: false,
    }),
  },
  additionalProperties: false,
};

/** `placement` with the keys of `patch` laid over it as the detail pane's
 *  rows store them; `null` takes a key back to the type's default. */
export function withPlacement(placement: ResourcePlacement | undefined, patch: Record<string, unknown>): ResourcePlacement | undefined {
  let next = placement;
  for (const [name, given] of Object.entries(patch)) {
    const key = name as keyof ResourcePlacement;
    let value = given;
    if (value === null || (key === 'rotate' && value === 'none')) value = undefined;
    if (key === 'width' && value !== undefined && typeof value === 'object') {
      // A width given as a length (#1461): physical units only.
      const len = value as { value?: unknown; unit?: unknown };
      if (typeof len.value !== 'number' || !(len.value > 0) || !WIDTH_UNITS.includes(len.unit as string)) {
        throw new ToolError(`placement.width as a length is { value, unit } with a value above 0 and a unit among ${WIDTH_UNITS.join(', ')}, not ${JSON.stringify(given)}.`);
      }
    } else if ((key === 'width' || key === 'minScale') && value !== undefined && !((value as number) > 0 && (value as number) <= 1)) {
      throw new ToolError(`placement.${key} is a share, above 0 and up to 1 (0.5 for a half)${key === 'width' ? ', or a length { value, unit } in mm, cm, in or pt' : ''}, not ${JSON.stringify(given)}.`);
    }
    if (key === 'wrapGap' && value !== undefined) {
      const gap = value as { value?: unknown; unit?: unknown };
      if (typeof gap.value !== 'number' || typeof gap.unit !== 'string') throw new ToolError('placement.wrapGap is a length: { value, unit } with a unit such as pt, mm or em.');
    }
    if (key === 'pin' && value !== undefined) {
      const problem = pinProblem(value);
      if (problem) throw new ToolError(`placement.pin: ${problem}, not ${JSON.stringify(given)}. null takes the float back to automatic.`);
      value = cleanPinInput(value as ResourcePin);
    }
    next = placementWith(next, key, value as never);
  }
  return next;
}

/** The paths of `config` whose `fontFamily` setting names `family`. */
export function settingsNaming(config: PostextConfig, family: string): string[] {
  const paths: string[] = [];
  const visit = (node: unknown, path: string): void => {
    if (!node || typeof node !== 'object') return;
    if (Array.isArray(node)) {
      node.forEach((item, i) => visit(item, `${path}[${i}]`));
      return;
    }
    for (const [key, value] of Object.entries(node)) {
      const at = path ? `${path}.${key}` : key;
      if (typeof value === 'string') {
        if (/fontFamily$/i.test(key) && primaryFontFamily(value) === family) paths.push(at);
      } else if (at !== 'customFonts') visit(value, at);
    }
  };
  visit(config, '');
  return paths;
}

export const faceOf = (v: CustomFontVariant): { weight: number; style: string; file: string } => ({ weight: v.weight, style: v.style, file: v.fileName ?? v.format });

/** The diagram languages supported on `kind: 'diagram'` resources (#1958). */
const DIAGRAM_FORMATS: readonly DiagramInput[] = ['mermaid', 'dot', 'd2', 'plantuml'];
const DIMENSION_UNITS: readonly DimensionUnit[] = ['cm', 'mm', 'in', 'pt', 'px', 'em', 'rem'];

export const DIAGRAM_SCHEMA: JsonSchema = {
  type: 'object',
  description: 'A diagram or chart written as code (#1958), drawn by Postext in the book\'s fonts: format (mermaid, dot, d2, plantuml), source, and optional theme, layout hints (nudge) and HTML step reveal. On an existing diagram resource, what is given changes and the rest is kept; null removes an optional field.',
  properties: {
    format: { type: 'string', enum: DIAGRAM_FORMATS, description: 'The diagram language (default mermaid for a new diagram).' },
    source: { type: 'string', description: 'The diagram\'s source code.' },
    theme: { type: ['string', 'null'], description: 'A built-in diagram theme or a diagramThemes id; null uses the book\'s diagrams.theme.' },
    nudge: {
      type: ['object', 'null'],
      description: 'Layout hints moving graph nodes by node id, in em: { "B": { "x": 1.5, "y": -1 } }. null clears all hints.',
      additionalProperties: {
        type: 'object',
        properties: { x: { type: 'number' }, y: { type: 'number' } },
        required: ['x', 'y'],
        additionalProperties: false,
      },
    },
    reveal: { type: ['string', 'null'], enum: ['steps', 'none', null], description: 'Sequence diagram step reveal in HTML: steps, none, or null for the book default.' },
  },
  additionalProperties: false,
};

export interface DiagramInputArg {
  format?: DiagramInput;
  source?: string;
  theme?: string | null;
  nudge?: Record<string, { x: number; y: number }> | null;
  reveal?: 'steps' | 'none' | null;
}

/** Merge diagram edits over an existing diagram record, or build a fresh one. */
export function withDiagram(
  current: Resource['diagram'] | undefined,
  input: DiagramInputArg,
  opts: { fresh: boolean },
): NonNullable<Resource['diagram']> {
  if (opts.fresh && (typeof input.source !== 'string' || input.source.trim().length === 0)) {
    throw new ToolError('A new diagram resource needs diagram.source.');
  }
  const format = input.format ?? current?.format ?? 'mermaid';
  if (!DIAGRAM_FORMATS.includes(format)) {
    throw new ToolError(`diagram.format must be one of ${DIAGRAM_FORMATS.join(', ')}.`);
  }
  const next: NonNullable<Resource['diagram']> = {
    ...(current ?? { format, source: '' }),
    format,
    ...(input.source !== undefined ? { source: input.source } : {}),
  };
  if (input.theme !== undefined) {
    if (input.theme === null || input.theme.trim() === '') delete next.theme;
    else next.theme = input.theme;
  }
  if (input.reveal !== undefined) {
    if (input.reveal === null) delete next.reveal;
    else next.reveal = input.reveal;
  }
  if (input.nudge !== undefined) {
    if (input.nudge === null) {
      delete next.nudge;
    } else {
      const cleaned: Record<string, { x: number; y: number }> = {};
      for (const [nodeId, offset] of Object.entries(input.nudge)) {
        if (!offset || typeof offset !== 'object' || typeof offset.x !== 'number' || typeof offset.y !== 'number' || !Number.isFinite(offset.x) || !Number.isFinite(offset.y)) {
          throw new ToolError(`diagram.nudge.${nodeId} must be { x, y } with finite numbers.`);
        }
        cleaned[nodeId] = { x: offset.x, y: offset.y };
      }
      if (Object.keys(cleaned).length > 0) next.nudge = cleaned;
      else delete next.nudge;
    }
  }
  return next;
}

export const PRINT_COLOR_SCHEMA: JsonSchema = {
  type: ['object', 'null'],
  description: 'How this picture\'s colours are read in print, over the book\'s print.imageColor. Merged key by key; null removes printColor (or a key set to null returns that key to the book default).',
  properties: {
    embeddedProfile: nullable({ type: 'string', enum: ['use', 'ignore'], description: 'Read the picture\'s embedded ICC profile (use) or treat RGB as sRGB (ignore).' }),
    assignedRgbProfile: nullable({
      type: 'object',
      description: 'A stored .icc profile assigned to this RGB picture.',
      properties: { name: { type: 'string' }, fileId: { type: 'string' } },
      required: ['name', 'fileId'],
      additionalProperties: false,
    }),
    grayDotGain: nullable({ type: ['string', 'number'], description: 'Greyscale dot-gain compensation: "profile", "none", or a percentage (0 to 100).' }),
    cmykProfile: nullable({ type: 'string', enum: ['convert', 'keep'], description: 'Separate a CMYK picture for the output condition (convert) or keep its values (keep).' }),
  },
  additionalProperties: false,
};

/** Merge printColor edits over an existing record; null removes printColor. */
export function withPrintColor(
  current: PrintImageColorConfig | undefined,
  patch: Record<string, unknown> | null,
): PrintImageColorConfig | undefined {
  if (patch === null) return undefined;
  const next: PrintImageColorConfig = { ...current };
  for (const [key, value] of Object.entries(patch)) {
    if (key === 'embeddedProfile') {
      if (value === null) delete next.embeddedProfile;
      else if (value === 'use' || value === 'ignore') next.embeddedProfile = value;
      else throw new ToolError('printColor.embeddedProfile must be "use", "ignore", or null.');
    } else if (key === 'cmykProfile') {
      if (value === null) delete next.cmykProfile;
      else if (value === 'convert' || value === 'keep') next.cmykProfile = value;
      else throw new ToolError('printColor.cmykProfile must be "convert", "keep", or null.');
    } else if (key === 'grayDotGain') {
      if (value === null) delete next.grayDotGain;
      else if (value === 'profile' || value === 'none') next.grayDotGain = value;
      else if (typeof value === 'number' && Number.isFinite(value) && value >= 0 && value <= 100) next.grayDotGain = value;
      else throw new ToolError('printColor.grayDotGain must be "profile", "none", a number from 0 to 100, or null.');
    } else if (key === 'assignedRgbProfile') {
      if (value === null) delete next.assignedRgbProfile;
      else if (value && typeof value === 'object' && typeof (value as { name?: unknown }).name === 'string' && typeof (value as { fileId?: unknown }).fileId === 'string') {
        next.assignedRgbProfile = { name: (value as { name: string }).name, fileId: (value as { fileId: string }).fileId };
      } else {
        throw new ToolError('printColor.assignedRgbProfile must be { name, fileId } or null.');
      }
    }
  }
  return Object.keys(next).length > 0 ? next : undefined;
}

export const CONTOUR_SCHEMA: JsonSchema = {
  type: ['object', 'null'],
  description: 'The shape text runs round when placement.wrap is "contour" (#883): a polygon (points, at least 3 { x, y } vertices in 0–1), bitmap alpha channel settings (alpha, threshold 0–1), and margin ({ value, unit }). Merged key by key; null removes contour.',
  properties: {
    points: nullable({
      type: 'array',
      minItems: 3,
      items: {
        type: 'object',
        properties: {
          x: { type: 'number', minimum: 0, maximum: 1 },
          y: { type: 'number', minimum: 0, maximum: 1 },
        },
        required: ['x', 'y'],
        additionalProperties: false,
      },
      description: 'Polygon outline in fractions of the picture (0 to 1), at least 3 points.',
    }),
    alpha: nullable({ type: 'boolean', description: 'Trace the bitmap\'s alpha channel (default true).' }),
    threshold: nullable({ type: 'number', minimum: 0, maximum: 1, description: 'Alpha opacity threshold, 0 to 1 (default 0.5).' }),
    margin: nullable({
      type: 'object',
      description: 'Space between the contour shape and surrounding text, as { value, unit }.',
      properties: { value: { type: 'number' }, unit: { type: 'string', enum: DIMENSION_UNITS } },
      required: ['value', 'unit'],
      additionalProperties: false,
    }),
  },
  additionalProperties: false,
};

/** Merge contour edits over an existing record; null removes contour. */
export function withContour(
  current: ResourceContour | undefined,
  patch: Record<string, unknown> | null,
): ResourceContour | undefined {
  if (patch === null) return undefined;
  const next: ResourceContour = { ...current };
  for (const [key, value] of Object.entries(patch)) {
    if (key === 'points') {
      if (value === null) {
        delete next.points;
      } else if (Array.isArray(value) && value.length >= 3) {
        const pts: { x: number; y: number }[] = [];
        for (const p of value) {
          if (!p || typeof p !== 'object' || typeof (p as { x?: unknown }).x !== 'number' || typeof (p as { y?: unknown }).y !== 'number') {
            throw new ToolError('contour.points entries must be { x, y } numbers in 0..1.');
          }
          const { x, y } = p as { x: number; y: number };
          if (!(x >= 0 && x <= 1 && y >= 0 && y <= 1)) {
            throw new ToolError('contour.points coordinates must be between 0 and 1.');
          }
          pts.push({ x, y });
        }
        next.points = pts;
      } else {
        throw new ToolError('contour.points must be an array of at least 3 { x, y } points, or null.');
      }
    } else if (key === 'alpha') {
      if (value === null) delete next.alpha;
      else if (typeof value === 'boolean') next.alpha = value;
      else throw new ToolError('contour.alpha must be a boolean or null.');
    } else if (key === 'threshold') {
      if (value === null) delete next.threshold;
      else if (typeof value === 'number' && Number.isFinite(value) && value >= 0 && value <= 1) next.threshold = value;
      else throw new ToolError('contour.threshold must be a number between 0 and 1, or null.');
    } else if (key === 'margin') {
      if (value === null) delete next.margin;
      else if (value && typeof value === 'object' && typeof (value as { value?: unknown }).value === 'number' && DIMENSION_UNITS.includes((value as { unit?: unknown }).unit as DimensionUnit)) {
        next.margin = { value: (value as Dimension).value, unit: (value as Dimension).unit };
      } else {
        throw new ToolError(`contour.margin must be { value, unit } with unit among ${DIMENSION_UNITS.join(', ')}, or null.`);
      }
    }
  }
  return Object.keys(next).length > 0 ? next : undefined;
}
