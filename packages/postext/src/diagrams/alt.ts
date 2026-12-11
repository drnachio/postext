// Alt text made from a diagram's model (#1958) when its source gives none
// (`accTitle` / `accDescr`) and its fence has no `alt`: what kind of
// diagram it is and what it holds, then, as a longer description, how its
// parts connect. The connections use arrows, which read in any language;
// the few words are in the document's language.
import type { DiagramModel } from './model.js';

interface Words {
  kinds: Record<string, string>;
  more: (n: number) => string;
  largest: string;
}

const WORDS: Record<string, Words> = {
  en: {
    kinds: { flowchart: 'Flowchart', sequence: 'Sequence diagram', state: 'State diagram', class: 'Class diagram', er: 'Entity-relationship diagram', pie: 'Pie chart', xychart: 'Chart', quadrant: 'Quadrant chart' },
    more: (n) => `and ${n} more`,
    largest: 'largest',
  },
  es: {
    kinds: { flowchart: 'Diagrama de flujo', sequence: 'Diagrama de secuencia', state: 'Diagrama de estados', class: 'Diagrama de clases', er: 'Diagrama entidad-relación', pie: 'Gráfico circular', xychart: 'Gráfico', quadrant: 'Gráfico de cuadrantes' },
    more: (n) => `y ${n} más`,
    largest: 'mayor',
  },
  ca: {
    kinds: { flowchart: 'Diagrama de flux', sequence: 'Diagrama de seqüència', state: "Diagrama d'estats", class: 'Diagrama de classes', er: 'Diagrama entitat-relació', pie: 'Gràfic circular', xychart: 'Gràfic', quadrant: 'Gràfic de quadrants' },
    more: (n) => `i ${n} més`,
    largest: 'més gran',
  },
  fr: {
    kinds: { flowchart: 'Logigramme', sequence: 'Diagramme de séquence', state: "Diagramme d'états", class: 'Diagramme de classes', er: 'Diagramme entité-association', pie: 'Graphique circulaire', xychart: 'Graphique', quadrant: 'Graphique en quadrants' },
    more: (n) => `et ${n} de plus`,
    largest: 'le plus grand',
  },
  de: {
    kinds: { flowchart: 'Flussdiagramm', sequence: 'Sequenzdiagramm', state: 'Zustandsdiagramm', class: 'Klassendiagramm', er: 'Entity-Relationship-Diagramm', pie: 'Kreisdiagramm', xychart: 'Diagramm', quadrant: 'Quadrantendiagramm' },
    more: (n) => `und ${n} weitere`,
    largest: 'größter Anteil',
  },
  it: {
    kinds: { flowchart: 'Diagramma di flusso', sequence: 'Diagramma di sequenza', state: 'Diagramma degli stati', class: 'Diagramma delle classi', er: 'Diagramma entità-relazione', pie: 'Grafico a torta', xychart: 'Grafico', quadrant: 'Grafico a quadranti' },
    more: (n) => `e altri ${n}`,
    largest: 'maggiore',
  },
  pt: {
    kinds: { flowchart: 'Fluxograma', sequence: 'Diagrama de sequência', state: 'Diagrama de estados', class: 'Diagrama de classes', er: 'Diagrama entidade-relacionamento', pie: 'Gráfico de pizza', xychart: 'Gráfico', quadrant: 'Gráfico de quadrantes' },
    more: (n) => `e mais ${n}`,
    largest: 'maior',
  },
};

function wordsFor(lang: string | undefined): Words {
  const base = (lang ?? 'en').toLowerCase().split(/[-_]/)[0]!;
  return WORDS[base] ?? WORDS.en!;
}

const clean = (s: string) => s.replace(/\s+/g, ' ').trim();

function list(names: string[], w: Words, max = 8): string {
  const shown = names.filter(Boolean).slice(0, max);
  const rest = names.filter(Boolean).length - shown.length;
  return shown.join(', ') + (rest > 0 ? `, ${w.more(rest)}` : '');
}

/** The alt text and the longer description of `model`. */
export function describeDiagram(model: DiagramModel, lang?: string, title?: string): { alt: string; description: string } {
  const w = wordsFor(lang);
  const kind = model.kind === 'xychart' && model.series.length > 0 ? w.kinds.xychart! : w.kinds[model.kind]!;
  const head = title ? `${kind}: ${clean(title)}` : kind;
  switch (model.kind) {
    case 'flowchart':
    case 'state':
    case 'class':
    case 'er': {
      const label = (id: string) => clean(model.nodes.find((n) => n.id === id)?.label || id);
      const names = model.nodes.filter((n) => n.shape !== 'start' && n.shape !== 'end' && n.shape !== 'bar' && n.label).map((n) => clean(n.label));
      const links = model.edges.filter((e) => e.line !== 'invisible').map((e) => `${label(e.from) || '●'} → ${label(e.to) || '◉'}${e.label ? ` (${clean(e.label)})` : ''}`);
      return { alt: `${head} (${names.length}): ${list(names, w)}.`, description: links.join('; ') };
    }
    case 'sequence': {
      const name = (id: string) => clean(model.participants.find((p) => p.id === id)?.label ?? id);
      const steps = model.events.filter((e) => e.type === 'message').map((e) => (e.type === 'message' ? `${name(e.from)} → ${name(e.to)}${e.text ? `: ${clean(e.text)}` : ''}` : ''));
      return { alt: `${head} (${model.participants.length}): ${list(model.participants.map((p) => clean(p.label)), w)}.`, description: steps.join('; ') };
    }
    case 'pie': {
      const total = model.slices.reduce((a, s) => a + Math.max(0, s.value), 0) || 1;
      const top = [...model.slices].sort((a, b) => b.value - a.value)[0];
      const pct = (v: number) => `${Math.round((v / total) * 1000) / 10} %`;
      const alt = `${head} (${model.slices.length})${top ? `, ${w.largest}: ${clean(top.label)} ${pct(top.value)}` : ''}.`;
      return { alt, description: model.slices.map((s) => `${clean(s.label)} ${pct(s.value)}`).join('; ') };
    }
    case 'xychart': {
      const cats = model.categories ?? [];
      const series = model.series.map((s) => `${s.label ? `${clean(s.label)}: ` : ''}${s.values.map((v, i) => `${cats[i] ?? i + 1} ${v}`).join(', ')}`);
      return { alt: `${head}${model.yTitle ? `, ${clean(model.yTitle)}` : ''}${cats.length ? ` (${list(cats, w, 6)})` : ''}.`, description: series.join('; ') };
    }
    case 'quadrant': {
      return { alt: `${head} (${model.points.length}): ${list(model.points.map((p) => clean(p.label)), w)}.`, description: model.points.map((p) => `${clean(p.label)} (${p.x}, ${p.y})`).join('; ') };
    }
  }
}
