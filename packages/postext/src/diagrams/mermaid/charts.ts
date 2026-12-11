// Mermaid's data charts (#1958): `pie`, `xychart-beta` and
// `quadrantChart`, read into the chart models.
import type { PieModel, QuadrantModel, XyChartModel } from '../model.js';
import { labelText, unquote, type SourceLine } from './common.js';

type Skipped = Array<{ line: number; text: string }>;

const numberList = (s: string): number[] =>
  s.replace(/^\[|\]$/g, '').split(',').map((x) => Number(x.trim())).filter((x) => Number.isFinite(x));

/** A list of labels `[a, "b c", d]`. */
function labelList(s: string): string[] {
  const body = s.trim().replace(/^\[|\]$/g, '');
  const out: string[] = [];
  const re = /\s*("([^"]*)"|[^,]+)\s*(?:,|$)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(body)) && m[0] !== '') out.push(m[2] ?? m[1]!.trim());
  return out;
}

export function parsePie(lines: SourceLine[], headerRest: string): { model: PieModel; title?: string; skipped: Skipped } {
  const model: PieModel = { kind: 'pie', showData: /\bshowData\b/.test(headerRest), slices: [] };
  const skipped: Skipped = [];
  const headTitle = /\btitle\s+(.+)$/.exec(headerRest);
  if (headTitle) model.title = labelText(headTitle[1]!);
  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if (/^showData$/.test(text)) { model.showData = true; continue; }
    if ((m = /^title\s+(.+)$/.exec(text))) { model.title = labelText(m[1]!); continue; }
    if ((m = /^("[^"]*"|'[^']*'|[^:]+?)\s*:\s*([-+]?\d*\.?\d+(?:e[-+]?\d+)?)\s*$/i.exec(text))) {
      model.slices.push({ label: labelText(unquote(m[1]!)), value: Number(m[2]) });
      continue;
    }
    skipped.push({ line, text });
  }
  return { model, ...(model.title ? { title: model.title } : {}), skipped };
}

export function parseXyChart(lines: SourceLine[], headerRest: string): { model: XyChartModel; title?: string; skipped: Skipped } {
  const model: XyChartModel = { kind: 'xychart', horizontal: /\bhorizontal\b/.test(headerRest), series: [] };
  const skipped: Skipped = [];
  const axis = (rest: string): { title?: string; categories?: string[]; range?: [number, number] } => {
    const out: { title?: string; categories?: string[]; range?: [number, number] } = {};
    let r = rest.trim();
    const t = /^("[^"]*"|[^\s[\d-][^\s[]*)\s*/.exec(r);
    if (t && !/^-?\d/.test(t[1]!)) { out.title = labelText(t[1]!); r = r.slice(t[0].length); }
    const range = /^(-?\d*\.?\d+)\s*-->\s*(-?\d*\.?\d+)$/.exec(r);
    if (range) out.range = [Number(range[1]), Number(range[2])];
    else if (r.startsWith('[')) out.categories = labelList(r);
    return out;
  };
  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if ((m = /^title\s+(.+)$/.exec(text))) { model.title = labelText(m[1]!); continue; }
    if ((m = /^x-axis\b\s*(.*)$/.exec(text))) {
      const a = axis(m[1]!);
      if (a.title) model.xTitle = a.title;
      if (a.categories) model.categories = a.categories;
      if (a.range) model.xRange = a.range;
      continue;
    }
    if ((m = /^y-axis\b\s*(.*)$/.exec(text))) {
      const a = axis(m[1]!);
      if (a.title) model.yTitle = a.title;
      if (a.range) model.yRange = a.range;
      continue;
    }
    if ((m = /^(bar|line)\s*(?:("[^"]*")\s*)?(\[.*\])$/.exec(text))) {
      model.series.push({ type: m[1] as 'bar' | 'line', ...(m[2] ? { label: unquote(m[2]) } : {}), values: numberList(m[3]!) });
      continue;
    }
    if (/^horizontal$/.test(text)) { model.horizontal = true; continue; }
    skipped.push({ line, text });
  }
  return { model, ...(model.title ? { title: model.title } : {}), skipped };
}

export function parseQuadrant(lines: SourceLine[]): { model: QuadrantModel; title?: string; skipped: Skipped } {
  const model: QuadrantModel = { kind: 'quadrant', quadrants: [], points: [] };
  const skipped: Skipped = [];
  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if ((m = /^title\s+(.+)$/.exec(text))) { model.title = labelText(m[1]!); continue; }
    if ((m = /^x-axis\s+(.+?)(?:\s*-->\s*(.+))?$/.exec(text))) {
      model.xLow = labelText(m[1]!);
      if (m[2]) model.xHigh = labelText(m[2]);
      continue;
    }
    if ((m = /^y-axis\s+(.+?)(?:\s*-->\s*(.+))?$/.exec(text))) {
      model.yLow = labelText(m[1]!);
      if (m[2]) model.yHigh = labelText(m[2]);
      continue;
    }
    if ((m = /^quadrant-([1-4])\s+(.+)$/.exec(text))) { model.quadrants[Number(m[1]) - 1] = labelText(m[2]!); continue; }
    if ((m = /^(.+?)(?::::([\w-]+))?\s*:\s*\[\s*([\d.]+)\s*,\s*([\d.]+)\s*\]/.exec(text))) {
      model.points.push({ label: labelText(m[1]!), x: Number(m[3]), y: Number(m[4]), classes: m[2] ? [m[2]] : [] });
      continue;
    }
    if (/^classDef\b/.test(text)) continue;
    skipped.push({ line, text });
  }
  return { model, ...(model.title ? { title: model.title } : {}), skipped };
}
