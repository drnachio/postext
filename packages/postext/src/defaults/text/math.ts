import type { EquationNumberingConfig, MathConfig, ResolvedEquationNumberingConfig, ResolvedMathConfig, Dimension } from '../../types.js';
import { dimensionsEqual, colorsEqual } from '../shared.js';

const DEFAULT_MATH_MARGIN_TOP: Dimension = { value: 0.8, unit: 'em' };
const DEFAULT_MATH_MARGIN_BOTTOM: Dimension = { value: 0.8, unit: 'em' };

/** Labelled equations numbered (1), (2)… through the document (#530). */
export const DEFAULT_EQUATION_NUMBERING: ResolvedEquationNumberingConfig = {
  enabled: true,
  numberingTemplate: '{n}',
  resetOn: 'never',
  counterFormat: 'decimal',
  format: '({n})',
};

export const DEFAULT_MATH_CONFIG: ResolvedMathConfig = {
  enabled: true,
  fontSizeScale: 1.0,
  marginTop: DEFAULT_MATH_MARGIN_TOP,
  marginBottom: DEFAULT_MATH_MARGIN_BOTTOM,
  indentAfterDisplay: true,
  keepWithLeadIn: false,
  snapToGrid: true,
  snapTopToGrid: false,
  equationNumbering: DEFAULT_EQUATION_NUMBERING,
  macros: {},
  output: { html: 'mathml+svg', epub: 'mathml+svg' },
  altText: 'tex',
  speech: { style: 'clearspeak' },
};

function resolveEquationNumbering(partial?: EquationNumberingConfig): ResolvedEquationNumberingConfig {
  const d = DEFAULT_EQUATION_NUMBERING;
  if (!partial) return { ...d };
  return {
    enabled: partial.enabled ?? d.enabled,
    numberingTemplate: partial.numberingTemplate ?? d.numberingTemplate,
    resetOn: partial.resetOn ?? d.resetOn,
    counterFormat: partial.counterFormat ?? d.counterFormat,
    format: partial.format ?? d.format,
  };
}

export function resolveMathConfig(partial?: MathConfig): ResolvedMathConfig {
  if (!partial) return { ...DEFAULT_MATH_CONFIG, equationNumbering: { ...DEFAULT_EQUATION_NUMBERING }, macros: {}, output: { ...DEFAULT_MATH_CONFIG.output }, speech: { ...DEFAULT_MATH_CONFIG.speech } };
  const resolved: ResolvedMathConfig = {
    enabled: partial.enabled ?? DEFAULT_MATH_CONFIG.enabled,
    fontSizeScale: partial.fontSizeScale ?? DEFAULT_MATH_CONFIG.fontSizeScale,
    marginTop: partial.marginTop ?? DEFAULT_MATH_CONFIG.marginTop,
    marginBottom: partial.marginBottom ?? DEFAULT_MATH_CONFIG.marginBottom,
    indentAfterDisplay: partial.indentAfterDisplay ?? DEFAULT_MATH_CONFIG.indentAfterDisplay,
    keepWithLeadIn: partial.keepWithLeadIn ?? DEFAULT_MATH_CONFIG.keepWithLeadIn,
    snapToGrid: partial.snapToGrid ?? DEFAULT_MATH_CONFIG.snapToGrid,
    snapTopToGrid: partial.snapTopToGrid ?? DEFAULT_MATH_CONFIG.snapTopToGrid,
    equationNumbering: resolveEquationNumbering(partial.equationNumbering),
    macros: { ...(partial.macros ?? {}) },
    output: {
      html: partial.output?.html ?? DEFAULT_MATH_CONFIG.output.html,
      epub: partial.output?.epub ?? DEFAULT_MATH_CONFIG.output.epub,
    },
    altText: partial.altText ?? DEFAULT_MATH_CONFIG.altText,
    speech: {
      style: partial.speech?.style ?? DEFAULT_MATH_CONFIG.speech.style,
      ...(partial.speech?.locale ? { locale: partial.speech.locale } : {}),
    },
  };
  if (partial.color !== undefined) resolved.color = partial.color;
  return resolved;
}

export function stripMathDefaults(math?: MathConfig): MathConfig | undefined {
  if (!math) return undefined;
  const result: MathConfig = {};
  let hasOverride = false;
  if (math.enabled !== undefined && math.enabled !== DEFAULT_MATH_CONFIG.enabled) {
    result.enabled = math.enabled;
    hasOverride = true;
  }
  if (math.fontSizeScale !== undefined && math.fontSizeScale !== DEFAULT_MATH_CONFIG.fontSizeScale) {
    result.fontSizeScale = math.fontSizeScale;
    hasOverride = true;
  }
  if (math.color !== undefined && (DEFAULT_MATH_CONFIG.color === undefined || !colorsEqual(math.color, DEFAULT_MATH_CONFIG.color))) {
    result.color = math.color;
    hasOverride = true;
  }
  if (math.marginTop !== undefined && !dimensionsEqual(math.marginTop, DEFAULT_MATH_CONFIG.marginTop)) {
    result.marginTop = math.marginTop;
    hasOverride = true;
  }
  if (math.marginBottom !== undefined && !dimensionsEqual(math.marginBottom, DEFAULT_MATH_CONFIG.marginBottom)) {
    result.marginBottom = math.marginBottom;
    hasOverride = true;
  }
  if (math.snapToGrid !== undefined && math.snapToGrid !== DEFAULT_MATH_CONFIG.snapToGrid) {
    result.snapToGrid = math.snapToGrid;
    hasOverride = true;
  }
  if (math.snapTopToGrid !== undefined && math.snapTopToGrid !== DEFAULT_MATH_CONFIG.snapTopToGrid) {
    result.snapTopToGrid = math.snapTopToGrid;
    hasOverride = true;
  }
  if (math.indentAfterDisplay !== undefined && math.indentAfterDisplay !== DEFAULT_MATH_CONFIG.indentAfterDisplay) {
    result.indentAfterDisplay = math.indentAfterDisplay;
    hasOverride = true;
  }
  if (math.keepWithLeadIn !== undefined && math.keepWithLeadIn !== DEFAULT_MATH_CONFIG.keepWithLeadIn) {
    result.keepWithLeadIn = math.keepWithLeadIn;
    hasOverride = true;
  }
  if (math.equationNumbering) {
    const d = DEFAULT_EQUATION_NUMBERING;
    const e = math.equationNumbering;
    const kept: EquationNumberingConfig = {};
    if (e.enabled !== undefined && e.enabled !== d.enabled) kept.enabled = e.enabled;
    if (e.numberingTemplate !== undefined && e.numberingTemplate !== d.numberingTemplate) kept.numberingTemplate = e.numberingTemplate;
    if (e.resetOn !== undefined && e.resetOn !== d.resetOn) kept.resetOn = e.resetOn;
    if (e.counterFormat !== undefined && e.counterFormat !== d.counterFormat) kept.counterFormat = e.counterFormat;
    if (e.format !== undefined && e.format !== d.format) kept.format = e.format;
    if (Object.keys(kept).length > 0) {
      result.equationNumbering = kept;
      hasOverride = true;
    }
  }
  // Accessible maths (#1959).
  if (math.macros && Object.keys(math.macros).length > 0) {
    result.macros = math.macros;
    hasOverride = true;
  }
  if (math.output) {
    const o: NonNullable<MathConfig['output']> = {};
    if (math.output.html !== undefined && math.output.html !== DEFAULT_MATH_CONFIG.output.html) o.html = math.output.html;
    if (math.output.epub !== undefined && math.output.epub !== DEFAULT_MATH_CONFIG.output.epub) o.epub = math.output.epub;
    if (Object.keys(o).length > 0) { result.output = o; hasOverride = true; }
  }
  if (math.altText !== undefined && math.altText !== DEFAULT_MATH_CONFIG.altText) {
    result.altText = math.altText;
    hasOverride = true;
  }
  if (math.speech) {
    const sp: NonNullable<MathConfig['speech']> = {};
    if (math.speech.style !== undefined && math.speech.style !== DEFAULT_MATH_CONFIG.speech.style) sp.style = math.speech.style;
    if (math.speech.locale) sp.locale = math.speech.locale;
    if (Object.keys(sp).length > 0) { result.speech = sp; hasOverride = true; }
  }
  return hasOverride ? result : undefined;
}
