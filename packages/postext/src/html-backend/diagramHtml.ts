// A diagram's body on screen (#1971): the drawing as the score painter sets
// it, each node with a link made a link over its box (its tooltip as the
// link's title), and a sequence diagram shown one message at a time when
// `diagrams.stepReveal` (or the fence's `reveal=steps`) asks for it. The
// steps run on radio buttons and CSS alone, so they work where the page's
// HTML is set without its scripts (the Sandbox's preview); print shows the
// whole drawing.
import type { ResolvedResourceBlock } from '../vdt.js';
import type { HtmlPaint } from './render.js';
import { stringsKeyOf } from '../hyphenation/locale.js';
import { renderScoreBodyHtml, resolveHtmlLinkHref } from './segmentText.js';
import { esc } from './textRuns.js';

/** What the step buttons say: `{n}` the step, `{total}` the steps. */
export interface DiagramStepWords {
  group: string;
  step: string;
  previous: string;
  next: string;
}

const WORDS: Record<string, DiagramStepWords> = {
  en: { group: 'Steps of the diagram', step: 'Step {n} of {total}', previous: 'Previous step', next: 'Next step' },
  es: { group: 'Pasos del diagrama', step: 'Paso {n} de {total}', previous: 'Paso anterior', next: 'Paso siguiente' },
  ca: { group: 'Passos del diagrama', step: 'Pas {n} de {total}', previous: 'Pas anterior', next: 'Pas següent' },
  pt: { group: 'Etapas do diagrama', step: 'Etapa {n} de {total}', previous: 'Etapa anterior', next: 'Próxima etapa' },
  fr: { group: 'Étapes du diagramme', step: 'Étape {n} sur {total}', previous: 'Étape précédente', next: 'Étape suivante' },
  de: { group: 'Schritte des Diagramms', step: 'Schritt {n} von {total}', previous: 'Vorheriger Schritt', next: 'Nächster Schritt' },
  it: { group: 'Passi del diagramma', step: 'Passo {n} di {total}', previous: 'Passo precedente', next: 'Passo successivo' },
  el: { group: 'Βήματα του διαγράμματος', step: 'Βήμα {n} από {total}', previous: 'Προηγούμενο βήμα', next: 'Επόμενο βήμα' },
  ru: { group: 'Шаги диаграммы', step: 'Шаг {n} из {total}', previous: 'Предыдущий шаг', next: 'Следующий шаг' },
  'zh-hans': { group: '图表步骤', step: '第 {n} 步，共 {total} 步', previous: '上一步', next: '下一步' },
  'zh-hant': { group: '圖表步驟', step: '第 {n} 步，共 {total} 步', previous: '上一步', next: '下一步' },
  ja: { group: '図の手順', step: '手順 {n}／{total}', previous: '前の手順', next: '次の手順' },
  ko: { group: '도식의 단계', step: '{total}단계 중 {n}단계', previous: '이전 단계', next: '다음 단계' },
  ar: { group: 'خطوات المخطط', step: 'الخطوة {n} من {total}', previous: 'الخطوة السابقة', next: 'الخطوة التالية' },
};

/** The step buttons' words for a book in `locale` (English for a language
 *  with none of its own). */
export function diagramStepWords(locale: string | undefined): DiagramStepWords {
  const key = stringsKeyOf(locale ?? 'en');
  return WORDS[key] ?? WORDS[key.split('-')[0]!] ?? WORDS.en!;
}

const n3 = (v: number): string => v.toFixed(3);

/** The links over a diagram's nodes (#1971), the drawing scaled by `k`
 *  and set at `(bx, by)`. */
export function diagramLinksHtml(rb: ResolvedResourceBlock, bx: number, by: number, k: number, paint: HtmlPaint): string {
  const nodes = rb.score?.diagram?.nodes;
  if (!nodes) return '';
  const html = paint.output === undefined || paint.output === 'html';
  return nodes.filter((nd) => nd.link).map((nd) => {
    const to = resolveHtmlLinkHref(nd.link!, paint.linkTargets);
    const rel = to.external ? ' rel="noopener noreferrer"' : '';
    const target = html && nd.target === '_blank' ? ' target="_blank"' : '';
    const title = nd.tooltip ? ` title="${esc(nd.tooltip)}"` : '';
    return `<a class="pt-diagram-link" href="${esc(to.href)}"${target}${rel}${title} aria-label="${esc(nd.label)}" style="position:absolute;left:${n3(bx + nd.x * k)}px;top:${n3(by + nd.y * k)}px;width:${n3(nd.w * k)}px;height:${n3(nd.h * k)}px;cursor:pointer;"></a>`;
  }).join('');
}

/** The height of the step buttons' strip: 44 px buttons, padding, border. */
const STEP_STRIP = 50;

/** A diagram's body: its drawing, its node links and, in the HTML output,
 *  its steps. */
export function renderDiagramBodyHtml(rb: ResolvedResourceBlock, bx: number, by: number, bw: number, bh: number, paint: HtmlPaint): string {
  const score = rb.score;
  const d = score?.diagram;
  const first = score?.systems[0];
  const k = first && first.width > 0 ? bw / first.width : 1;
  const steps = d?.steps ?? 0;
  const html = paint.output === undefined || paint.output === 'html';
  if (!d?.reveal || steps < 2 || !html) return renderScoreBodyHtml(rb, bx, by, bw, bh) + diagramLinksHtml(rb, bx, by, k, paint);
  const id = `pt-dgs-${rb.resource.id.replace(/[^\w-]/g, '_')}-${Math.round(bx)}-${Math.round(by)}`;
  const words = diagramStepWords(paint.rootLang ?? paint.lang);
  const say = (n: number) => words.step.replace('{n}', String(n)).replace('{total}', String(steps));
  const radios: string[] = [];
  const bars: string[] = [];
  const rules: string[] = [
    `#${id} .pt-dgs-r{position:absolute;width:1px;height:1px;margin:-1px;padding:0;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap;border:0;opacity:0}`,
    `#${id} .pt-dgs-bar{position:absolute;top:0;inset-inline-end:0;display:flex;align-items:center;gap:4px;padding:2px;background:rgba(255,255,255,.88);color:#141414;border:1px solid #6b6b6b;border-radius:6px;font:14px/1.2 system-ui,-apple-system,"Segoe UI",sans-serif}`,
    `#${id} .pt-dgs-c{display:none;align-items:center;gap:4px}`,
    `#${id} .pt-dgs-b{display:inline-flex;align-items:center;justify-content:center;min-width:44px;min-height:44px;border-radius:4px;cursor:pointer;font-size:20px;user-select:none}`,
    `#${id} .pt-dgs-b:hover{background:#e8e8e8}`,
    `#${id} .pt-dgs-x{opacity:.35;cursor:default}`,
    `#${id} .pt-dgs-r:focus-visible~.pt-dgs-bar{outline:3px solid #0b57d0;outline-offset:2px}`,
    `@media print{#${id} .pt-dgs-bar{display:none}#${id} [data-pt-step]{visibility:visible!important}}`,
  ];
  for (let n = 1; n <= steps; n++) {
    radios.push(`<input type="radio" class="pt-dgs-r" name="${id}" id="${id}-${n}" aria-label="${esc(say(n))}"${n === steps ? ' checked' : ''}/>`);
    const prev = n > 1
      ? `<label class="pt-dgs-b" for="${id}-${n - 1}" title="${esc(words.previous)}" aria-hidden="true">&#8249;</label>`
      : '<span class="pt-dgs-b pt-dgs-x" aria-hidden="true">&#8249;</span>';
    const next = n < steps
      ? `<label class="pt-dgs-b" for="${id}-${n + 1}" title="${esc(words.next)}" aria-hidden="true">&#8250;</label>`
      : '<span class="pt-dgs-b pt-dgs-x" aria-hidden="true">&#8250;</span>';
    bars.push(`<span class="pt-dgs-c pt-dgs-c${n}">${prev}<span aria-hidden="true">${n} / ${steps}</span>${next}</span>`);
    rules.push(`#${id}-${n}:checked~.pt-dgs-bar .pt-dgs-c${n}{display:inline-flex}`);
    if (n < steps) rules.push(`#${id}-${n}:checked~.pt-dgs-d [data-pt-step="${n + 1}"]{visibility:hidden}`);
  }
  // The drawing and its links inside the box, from its corner, drawn
  // smaller under a strip that holds the step buttons, so they cover
  // nothing; print draws it whole.
  const body = renderScoreBodyHtml(rb, 0, 0, bw, bh) + diagramLinksHtml(rb, 0, 0, k, paint);
  const strip = bh > STEP_STRIP * 3 ? STEP_STRIP : 0;
  const scale = strip ? (bh - strip) / bh : 1;
  if (strip) rules.push(`@media print{#${id} .pt-dgs-d{top:0!important;transform:none!important}}`);
  const fit = strip ? `transform:scale(${scale.toFixed(4)});transform-origin:50% 0;` : '';
  return `<div class="pt-dgs" id="${id}" role="group" aria-label="${esc(words.group)}" style="position:absolute;left:${bx}px;top:${by}px;width:${bw}px;height:${bh}px;">`
    + `<style>${rules.join('')}</style>${radios.join('')}`
    + `<div class="pt-dgs-d" style="position:absolute;left:0;top:${strip}px;width:${bw}px;height:${bh}px;${fit}">${body}</div>`
    + `<div class="pt-dgs-bar">${bars.join('')}</div></div>`;
}
