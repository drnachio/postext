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
    kinds: { flowchart: 'Flowchart', sequence: 'Sequence diagram', state: 'State diagram', class: 'Class diagram', er: 'Entity-relationship diagram', pie: 'Pie chart', xychart: 'Chart', quadrant: 'Quadrant chart', gantt: 'Gantt chart', timeline: 'Timeline', mindmap: 'Mind map', gitgraph: 'Git graph', journey: 'User journey' },
    more: (n) => `and ${n} more`,
    largest: 'largest',
  },
  es: {
    kinds: { flowchart: 'Diagrama de flujo', sequence: 'Diagrama de secuencia', state: 'Diagrama de estados', class: 'Diagrama de clases', er: 'Diagrama entidad-relación', pie: 'Gráfico circular', xychart: 'Gráfico', quadrant: 'Gráfico de cuadrantes', gantt: 'Diagrama de Gantt', timeline: 'Cronología', mindmap: 'Mapa mental', gitgraph: 'Grafo de Git', journey: 'Recorrido de usuario' },
    more: (n) => `y ${n} más`,
    largest: 'mayor',
  },
  ca: {
    kinds: { flowchart: 'Diagrama de flux', sequence: 'Diagrama de seqüència', state: "Diagrama d'estats", class: 'Diagrama de classes', er: 'Diagrama entitat-relació', pie: 'Gràfic circular', xychart: 'Gràfic', quadrant: 'Gràfic de quadrants', gantt: 'Diagrama de Gantt', timeline: 'Cronologia', mindmap: 'Mapa mental', gitgraph: 'Graf de Git', journey: "Recorregut d'usuari" },
    more: (n) => `i ${n} més`,
    largest: 'més gran',
  },
  fr: {
    kinds: { flowchart: 'Logigramme', sequence: 'Diagramme de séquence', state: "Diagramme d'états", class: 'Diagramme de classes', er: 'Diagramme entité-association', pie: 'Graphique circulaire', xychart: 'Graphique', quadrant: 'Graphique en quadrants', gantt: 'Diagramme de Gantt', timeline: 'Frise chronologique', mindmap: 'Carte mentale', gitgraph: 'Graphe Git', journey: 'Parcours utilisateur' },
    more: (n) => `et ${n} de plus`,
    largest: 'le plus grand',
  },
  de: {
    kinds: { flowchart: 'Flussdiagramm', sequence: 'Sequenzdiagramm', state: 'Zustandsdiagramm', class: 'Klassendiagramm', er: 'Entity-Relationship-Diagramm', pie: 'Kreisdiagramm', xychart: 'Diagramm', quadrant: 'Quadrantendiagramm', gantt: 'Gantt-Diagramm', timeline: 'Zeitleiste', mindmap: 'Mindmap', gitgraph: 'Git-Graph', journey: 'User Journey' },
    more: (n) => `und ${n} weitere`,
    largest: 'größter Anteil',
  },
  it: {
    kinds: { flowchart: 'Diagramma di flusso', sequence: 'Diagramma di sequenza', state: 'Diagramma degli stati', class: 'Diagramma delle classi', er: 'Diagramma entità-relazione', pie: 'Grafico a torta', xychart: 'Grafico', quadrant: 'Grafico a quadranti', gantt: 'Diagramma di Gantt', timeline: 'Linea del tempo', mindmap: 'Mappa mentale', gitgraph: 'Grafo Git', journey: 'Percorso utente' },
    more: (n) => `e altri ${n}`,
    largest: 'maggiore',
  },
  pt: {
    kinds: { flowchart: 'Fluxograma', sequence: 'Diagrama de sequência', state: 'Diagrama de estados', class: 'Diagrama de classes', er: 'Diagrama entidade-relacionamento', pie: 'Gráfico de pizza', xychart: 'Gráfico', quadrant: 'Gráfico de quadrantes', gantt: 'Gráfico de Gantt', timeline: 'Linha do tempo', mindmap: 'Mapa mental', gitgraph: 'Grafo do Git', journey: 'Jornada do usuário' },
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
    case 'gantt': {
      const day = (t: number) => dateText(t, lang, model.hasTime);
      const tasks = model.tasks.map((t) => `${clean(t.label)}: ${day(t.start)}${t.milestone ? '' : ` → ${day(t.end)}`}`);
      return { alt: `${head} (${model.tasks.length}): ${list(model.tasks.map((t) => clean(t.label)), w)}.`, description: tasks.join('; ') };
    }
    case 'timeline': {
      const periods = model.periods.map((p) => `${clean(p.label)}${p.events.length ? `: ${p.events.map(clean).join(', ')}` : ''}`);
      return { alt: `${head} (${model.periods.length}): ${list(model.periods.map((p) => clean(p.label)), w)}.`, description: periods.join('; ') };
    }
    case 'mindmap': {
      const root = model.root;
      const branches = (root?.children ?? []).map((c) => `${clean(c.label)}${c.children.length ? ` → ${c.children.map((g) => clean(g.label)).join(', ')}` : ''}`);
      return { alt: `${head}${root ? `: ${clean(root.label)}` : ''} (${root?.children.length ?? 0}): ${list((root?.children ?? []).map((c) => clean(c.label)), w)}.`, description: branches.join('; ') };
    }
    case 'gitgraph': {
      const branchNames = model.branches.map((b) => b.name);
      const merges = model.commits.filter((c) => c.type === 'merge').map((c) => {
        const from = model.commits.find((x) => x.id === c.parents[1])?.branch;
        return `${from ?? '?'} → ${c.branch}`;
      });
      return { alt: `${head} (${branchNames.length}): ${list(branchNames, w)}.`, description: merges.join('; ') };
    }
    case 'journey': {
      return { alt: `${head} (${model.tasks.length}): ${list(model.tasks.map((t) => clean(t.label)), w)}.`, description: model.tasks.map((t) => `${clean(t.label)} ${t.score}/5${t.actors.length ? ` (${t.actors.join(', ')})` : ''}`).join('; ') };
    }
  }
}

/** A date in the document's language, for the description of a Gantt chart. */
function dateText(t: number, lang: string | undefined, time: boolean): string {
  const o: Intl.DateTimeFormatOptions = { timeZone: 'UTC', year: 'numeric', month: 'short', day: 'numeric', ...(time ? { hour: '2-digit', minute: '2-digit' } : {}) };
  try {
    return new Intl.DateTimeFormat(lang || 'en', o).format(new Date(t));
  } catch {
    return new Date(t).toISOString().slice(0, time ? 16 : 10);
  }
}
