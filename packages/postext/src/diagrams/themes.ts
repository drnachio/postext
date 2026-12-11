// The built-in diagram themes (#1958) and the layer type every theme,
// the book's `diagrams` keys and the per-type overrides resolve into.
// Colours are strings: a hex value, `'none'`, or a reference resolved
// against the book: `@text` (body text colour), `@ink` (the diagram ink:
// `diagramStyle.inkColor`, else the palette's main colour), `@ink:NN` (a
// NN % tint of it over paper), `@paper` (white).
import type { Dimension } from '../types.js';

export interface ThemeLayer {
  font?: { family?: string; size?: Dimension; labelSize?: Dimension; titleSize?: Dimension; weight?: number; titleWeight?: number };
  node?: { fill?: string; stroke?: string; strokeWidth?: Dimension; radius?: Dimension; paddingX?: Dimension; paddingY?: Dimension; maxWidth?: Dimension; textColor?: string; shadow?: boolean; dash?: boolean };
  edge?: { color?: string; width?: Dimension; routing?: 'orthogonal' | 'spline' | 'straight'; cornerRadius?: Dimension; arrowHead?: 'filled' | 'open' | 'line'; capSize?: Dimension; labelBackground?: string; textColor?: string };
  group?: { fill?: string; stroke?: string; strokeWidth?: Dimension; textColor?: string; padding?: Dimension; radius?: Dimension; dash?: boolean; titleAlign?: 'left' | 'center' };
  note?: { fill?: string; stroke?: string; textColor?: string };
  spacing?: { node?: Dimension; rank?: Dimension };
  textColor?: string;
  background?: string;
  palette?: string[];
}

export interface ThemeClass {
  node?: { fill?: string; stroke?: string; strokeWidth?: Dimension; textColor?: string; dash?: boolean; fontWeight?: number };
  edge?: { color?: string; width?: Dimension; dash?: boolean };
}

export interface ThemeSpec extends ThemeLayer {
  id: string;
  name: string;
  extends?: string;
  sketch?: boolean;
  grid?: { color?: string; step?: Dimension };
  classes?: Record<string, ThemeClass>;
  types?: Partial<Record<string, ThemeLayer>>;
  sourceStyles?: 'classes' | 'ignore' | 'honour';
}

const pt = (value: number): Dimension => ({ value, unit: 'pt' });
const em = (value: number): Dimension => ({ value, unit: 'em' });
const px = (value: number): Dimension => ({ value, unit: 'px' });

/** Mermaid's own spacing and sizes, in px at its 16 px font. */
const MERMAID_GEOMETRY: ThemeLayer = {
  font: { family: 'body', size: em(0.95), labelSize: em(0.9), titleSize: em(1.1), weight: 400, titleWeight: 600 },
  node: { strokeWidth: px(1), radius: px(5), paddingX: em(1), paddingY: em(0.75), maxWidth: em(13) },
  edge: { width: px(1.4), routing: 'spline', cornerRadius: px(0), arrowHead: 'filled', capSize: em(0.55) },
  group: { strokeWidth: px(1), padding: em(0.9), radius: px(0), titleAlign: 'center' },
  spacing: { node: em(3), rank: em(3) },
};

/** Base of every theme: the book look. */
const BOOK: ThemeSpec = {
  id: 'book',
  name: 'Book',
  font: { family: 'body', size: em(0.85), labelSize: em(0.88), titleSize: em(1.08), weight: 400, titleWeight: 600 },
  textColor: '@text',
  background: 'none',
  node: { fill: '@paper', stroke: '@text', strokeWidth: pt(0.6), radius: pt(2), paddingX: em(0.85), paddingY: em(0.5), maxWidth: em(12), textColor: '@text', shadow: false, dash: false },
  edge: { color: '@text', width: pt(0.6), routing: 'orthogonal', cornerRadius: pt(3), arrowHead: 'filled', capSize: em(0.5), labelBackground: '@paper', textColor: '@text' },
  group: { fill: '#f5f5f3', stroke: '#9a9a96', strokeWidth: pt(0.4), textColor: '@text', padding: em(0.8), radius: pt(2), dash: false, titleAlign: 'left' },
  note: { fill: '#f1efe8', stroke: '#9a9a96', textColor: '@text' },
  spacing: { node: em(1.8), rank: em(2.6) },
  palette: ['#2f4b7c', '#e07b39', '#5c9e8f', '#a05195', '#d4a72c', '#6b8fb8', '#8c8c8c', '#c25b56'],
  sourceStyles: 'classes',
  classes: {
    critical: { node: { stroke: '#b3261e', strokeWidth: pt(1.2), fontWeight: 600 }, edge: { color: '#b3261e' } },
    muted: { node: { stroke: '#9a9a96', textColor: '#6f6f6b', dash: true }, edge: { color: '#9a9a96', dash: true } },
    accent: { node: { fill: '#e8eef7', stroke: '#2f4b7c' }, edge: { color: '#2f4b7c' } },
  },
};

export const BUILTIN_THEMES: ThemeSpec[] = [
  BOOK,
  {
    id: 'classic',
    name: 'Classic',
    extends: 'book',
    ...MERMAID_GEOMETRY,
    node: { ...MERMAID_GEOMETRY.node, fill: '#ececff', stroke: '#9370db', textColor: '#333333' },
    edge: { ...MERMAID_GEOMETRY.edge, color: '#333333', labelBackground: '#e8e8e8', textColor: '#333333' },
    group: { ...MERMAID_GEOMETRY.group, fill: '#ffffde', stroke: '#aaaa33', textColor: '#333333' },
    note: { fill: '#fff5ad', stroke: '#aaaa33', textColor: '#333333' },
    textColor: '#333333',
    palette: ['#ececff', '#ffffde', '#b9b9ff', '#e6e6a1', '#d5d5ff', '#ffff9c', '#a1a1ff', '#e6e65e'],
  },
  {
    id: 'ink',
    name: 'Single ink',
    extends: 'book',
    textColor: '@ink',
    node: { fill: 'none', stroke: '@ink', textColor: '@ink' },
    edge: { color: '@ink', labelBackground: '@paper', textColor: '@ink' },
    group: { fill: '@ink:8', stroke: '@ink:60', textColor: '@ink', dash: true },
    note: { fill: '@ink:12', stroke: '@ink:45', textColor: '@ink' },
    palette: ['@ink', '@ink:70', '@ink:50', '@ink:35', '@ink:22', '@ink:12'],
    classes: {
      critical: { node: { fill: '@ink:20', stroke: '@ink', strokeWidth: pt(1.2), fontWeight: 600 }, edge: { color: '@ink', width: pt(1.1) } },
      muted: { node: { stroke: '@ink:50', textColor: '@ink:60', dash: true }, edge: { color: '@ink:50', dash: true } },
      accent: { node: { fill: '@ink:15' } },
    },
  },
  {
    id: 'blueprint',
    name: 'Blueprint',
    extends: 'book',
    font: { family: 'mono', size: em(0.78), labelSize: em(0.9) },
    background: '#1e4d8c',
    textColor: '#ffffff',
    node: { fill: 'none', stroke: '#ffffff', textColor: '#ffffff', radius: pt(0) },
    edge: { color: '#ffffff', labelBackground: '#1e4d8c', textColor: '#ffffff', arrowHead: 'line' },
    group: { fill: 'none', stroke: '#9fc0ea', textColor: '#d5e4f7', dash: true },
    note: { fill: '#2d5f9e', stroke: '#9fc0ea', textColor: '#ffffff' },
    grid: { color: '#3a68a6', step: pt(8) },
    palette: ['#ffffff', '#9fc0ea', '#f4d35e', '#7bd389', '#f28f6b', '#c9b6f2'],
    classes: {
      critical: { node: { stroke: '#f4d35e', textColor: '#f4d35e', strokeWidth: pt(1.2) }, edge: { color: '#f4d35e' } },
      muted: { node: { stroke: '#7fa3d4', textColor: '#9fc0ea', dash: true }, edge: { color: '#7fa3d4', dash: true } },
      accent: { node: { fill: '#2d5f9e' } },
    },
  },
  {
    id: 'sketch',
    name: 'Sketch',
    extends: 'book',
    sketch: true,
    node: { fill: '#fbfaf6', strokeWidth: pt(0.8), radius: pt(3) },
    edge: { routing: 'spline', width: pt(0.8), arrowHead: 'line' },
    group: { fill: 'none', dash: true },
  },
  {
    id: 'mermaid-default',
    name: 'Mermaid default',
    extends: 'classic',
    sourceStyles: 'honour',
  },
  {
    id: 'mermaid-neutral',
    name: 'Mermaid neutral',
    extends: 'mermaid-default',
    node: { fill: '#eeeeee', stroke: '#999999', textColor: '#333333' },
    edge: { color: '#666666', labelBackground: '#ffffff', textColor: '#333333' },
    group: { fill: '#ffffff', stroke: '#aaaaaa', textColor: '#333333' },
    note: { fill: '#666666', stroke: '#999999', textColor: '#ffffff' },
    palette: ['#eeeeee', '#d4d4d4', '#bbbbbb', '#a1a1a1', '#888888', '#6e6e6e'],
  },
  {
    id: 'mermaid-dark',
    name: 'Mermaid dark',
    extends: 'mermaid-default',
    background: '#333333',
    textColor: '#cccccc',
    node: { fill: '#1f2020', stroke: '#cccccc', textColor: '#cccccc' },
    edge: { color: '#d3d3d3', labelBackground: '#585858', textColor: '#cccccc' },
    group: { fill: '#585858', stroke: '#cccccc', textColor: '#cccccc' },
    note: { fill: '#585858', stroke: '#cccccc', textColor: '#cccccc' },
    palette: ['#1f2020', '#585858', '#6b6b6b', '#8e8e8e', '#b1b1b1', '#d4d4d4'],
  },
  {
    id: 'mermaid-forest',
    name: 'Mermaid forest',
    extends: 'mermaid-default',
    node: { fill: '#cde498', stroke: '#13540c', textColor: '#000000' },
    edge: { color: '#000000', labelBackground: '#e8e8e8', textColor: '#000000' },
    group: { fill: '#cdffb2', stroke: '#6eaa49', textColor: '#000000' },
    note: { fill: '#fff5ad', stroke: '#6eaa49', textColor: '#000000' },
    palette: ['#cde498', '#cdffb2', '#a3c96b', '#98d17a', '#6eaa49', '#3e7f2a'],
  },
  {
    id: 'mermaid-base',
    name: 'Mermaid base',
    extends: 'mermaid-default',
    node: { fill: '#fff4dd', stroke: '#9f6d18', textColor: '#333333' },
    edge: { color: '#333333', labelBackground: '#ffffff', textColor: '#333333' },
    group: { fill: '#ffffde', stroke: '#9f6d18', textColor: '#333333' },
    note: { fill: '#fff5ad', stroke: '#9f6d18', textColor: '#333333' },
    palette: ['#fff4dd', '#f4d8a6', '#e9bb6f', '#d99c3a', '#b47b1e', '#8a5c12'],
  },
];

/** Mermaid's `%%{init: {theme}}%%` names, as Postext themes. */
export const MERMAID_THEME_NAMES: Record<string, string> = {
  default: 'mermaid-default',
  neutral: 'mermaid-neutral',
  dark: 'mermaid-dark',
  forest: 'mermaid-forest',
  base: 'mermaid-base',
};

export const BUILTIN_THEME_IDS = BUILTIN_THEMES.map((t) => t.id);
