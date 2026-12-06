/**
 * The viewer's stylesheet, added once per document. Hosts restyle it with
 * the custom properties on `.postext-viewer` (or any ancestor). The build
 * writes the same text to `postext-viewer/styles.css`.
 */
const CSS = `
.postext-viewer{--pv-background:#e8e6e1;--pv-page-shadow:0 1px 3px rgb(0 0 0/.18),0 4px 14px rgb(0 0 0/.1);--pv-selection:rgb(47 111 214/.3);--pv-caret:#111;--pv-caret-width:2px;--pv-focus:#2f6fd6;--pv-page-background:#fff;position:relative;width:100%;height:100%;min-height:0;overflow:hidden;background:var(--pv-background);outline:none}
.postext-viewer:focus-visible{box-shadow:inset 0 0 0 3px var(--pv-focus)}
.postext-viewer .pv-scroll{position:absolute;inset:0;overflow:auto;overscroll-behavior:contain}
.postext-viewer .pv-track{position:relative;overflow:clip;touch-action:pan-x pan-y pinch-zoom}
.postext-viewer .pv-page{position:absolute;background:var(--pv-page-background);box-shadow:var(--pv-page-shadow);user-select:none;-webkit-user-select:none}
.postext-viewer .pv-page[data-cut]{background:none}
.postext-viewer .pv-page[data-cut~=outline]{box-shadow:none}
.postext-viewer .pv-page[data-side=left]{clip-path:inset(-100vmax 0 -100vmax -100vmax)}
.postext-viewer .pv-page[data-side=right]{clip-path:inset(-100vmax -100vmax -100vmax 0)}
.postext-viewer .pv-page>canvas{position:absolute;inset:0;width:100%;height:100%;pointer-events:none}
.postext-viewer .pv-overlay{position:absolute;transform-origin:0 0;pointer-events:none}
.postext-viewer .pv-host{position:absolute;left:0;top:0;transform-origin:0 0;pointer-events:none}
.postext-viewer .pv-host.pv-screen{width:100%;height:100%}
:where(.postext-viewer .pv-host)>*{pointer-events:auto}
.postext-viewer .pv-mark{position:absolute;padding:0;margin:0;border:0;background:none;pointer-events:none;border-radius:2px}
.postext-viewer .pv-mark:focus-visible{outline:3px solid var(--pv-focus);outline-offset:2px}
.postext-viewer .pv-caret{position:absolute;z-index:2;width:var(--pv-caret-width);min-width:1px;background:var(--pv-caret);transform-origin:50% 0;pointer-events:none}
.postext-viewer .pv-caret.pv-blink{animation:pv-caret-blink 1.06s steps(1,end) infinite}
.postext-viewer:not(.pv-focused) .pv-caret,.postext-viewer .pv-caret.pv-caret-range{display:none}
@keyframes pv-caret-blink{50%{opacity:0}}
.postext-viewer .pv-input{position:absolute;z-index:1;width:1px;min-height:1px;margin:0;padding:0;border:0;outline:none;overflow:hidden;white-space:pre;opacity:0;color:transparent;caret-color:transparent;pointer-events:none;user-select:text;-webkit-user-select:text}
.postext-viewer .pv-composition{position:absolute;z-index:2;transform-origin:0 0;white-space:pre;color:var(--pv-caret);background:var(--pv-page-background);box-shadow:inset 0 -1px var(--pv-caret),1px 0 var(--pv-caret);pointer-events:none}
.postext-viewer.pv-composing .pv-caret{display:none}
.postext-viewer .pv-live{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}
@media (prefers-reduced-motion:reduce){.postext-viewer .pv-scroll{scroll-behavior:auto}.postext-viewer .pv-caret.pv-blink{animation:none}}
`;

const ID = 'postext-viewer-style';

/** The stylesheet's text, for a host that adds it to the page itself
 *  (`injectStyles: false`). */
export const viewerStyles: string = CSS.trim() + '\n';

export function addStyles(doc: Document, nonce?: string): void {
  if (doc.getElementById(ID)) return;
  const style = doc.createElement('style');
  style.id = ID;
  if (nonce) style.nonce = nonce;
  style.textContent = CSS;
  doc.head.appendChild(style);
}
