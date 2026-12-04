/**
 * The viewer's stylesheet, added once per document. Hosts restyle it with
 * the custom properties on `.postext-viewer` (or any ancestor).
 */
const CSS = `
.postext-viewer{--pv-background:#e8e6e1;--pv-page-shadow:0 1px 3px rgb(0 0 0/.18),0 4px 14px rgb(0 0 0/.1);--pv-selection:rgb(47 111 214/.3);--pv-focus:#2f6fd6;--pv-page-background:#fff;position:relative;width:100%;height:100%;min-height:0;overflow:hidden;background:var(--pv-background);outline:none}
.postext-viewer:focus-visible{box-shadow:inset 0 0 0 3px var(--pv-focus)}
.postext-viewer .pv-scroll{position:absolute;inset:0;overflow:auto;overscroll-behavior:contain}
.postext-viewer .pv-track{position:relative;touch-action:pan-x pan-y pinch-zoom}
.postext-viewer .pv-page{position:absolute;overflow:hidden;background:var(--pv-page-background);box-shadow:var(--pv-page-shadow);user-select:none;-webkit-user-select:none}
.postext-viewer .pv-page>canvas{position:absolute;inset:0;width:100%;height:100%;pointer-events:none}
.postext-viewer .pv-overlay{position:absolute;transform-origin:0 0;pointer-events:none}
.postext-viewer .pv-host{position:absolute;inset:0}
.postext-viewer .pv-host *{pointer-events:auto}
.postext-viewer .pv-mark{position:absolute;padding:0;margin:0;border:0;background:none;pointer-events:none;border-radius:2px}
.postext-viewer .pv-mark:focus-visible{outline:3px solid var(--pv-focus);outline-offset:2px}
.postext-viewer .pv-live{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}
@media (prefers-reduced-motion:reduce){.postext-viewer .pv-scroll{scroll-behavior:auto}}
`;

const ID = 'postext-viewer-style';

export function addStyles(doc: Document): void {
  if (doc.getElementById(ID)) return;
  const style = doc.createElement('style');
  style.id = ID;
  style.textContent = CSS;
  doc.head.appendChild(style);
}
