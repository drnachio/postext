// Writes dist/styles.css (#1938) for an app that imports
// `postext-sandbox/styles.css` and does not run Tailwind: every Tailwind
// class the Sandbox uses, its theme (theme.css) and Tailwind's reset.
//
// None of it reaches the rest of the app's page, and the app's own element
// rules (`button { … }`) do not reach the Sandbox:
//   - the reset sits in `@scope ([data-postext-sandbox])`, unlayered, so it
//     wins over the app's element rules by scope proximity;
//   - each utility is prefixed with
//     `:where([data-postext-sandbox], [data-postext-sandbox] *)`, unlayered:
//     it matches the Sandbox root and what is inside it, with the specificity
//     Tailwind gave it, so it still wins over the reset;
//   - the Sandbox's own rules (ui/styles.ts) come after, in the page body.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import postcss from 'postcss';
import tailwind from '@tailwindcss/postcss';

const require = createRequire(import.meta.url);
const tailwindRequire = createRequire(require.resolve('@tailwindcss/postcss'));
const { transform: transformCss } = createRequire(tailwindRequire.resolve('@tailwindcss/node'))('lightningcss');
const input = fileURLToPath(new URL('../styles/sandbox.css', import.meta.url));
const output = fileURLToPath(new URL('../dist/styles.css', import.meta.url));
const ROOT = '[data-postext-sandbox]';
const PREFIX = `:where(${ROOT}, ${ROOT} *)`;

// The reset's page rules (`html, :host`) apply to the Sandbox root instead.
const preflight = readFileSync(require.resolve('tailwindcss/preflight.css'), 'utf8')
  .replace(/^html,\s*\n:host\s*\{/m, ':scope {');
if (!preflight.includes(':scope {')) throw new Error('preflight.css changed: update scripts/styles.mjs');

/** Utilities only: not the reset (in @scope), the theme, keyframes, the
 *  `@property` fallbacks, nor theme.css's own rules (on the root or :root). */
function prefixUtilities() {
  return {
    postcssPlugin: 'postext-sandbox-prefix',
    Rule(rule) {
      for (let p = rule.parent; p && p.type !== 'root'; p = p.parent) {
        if (p.type === 'atrule' && ['scope', 'layer', 'keyframes', 'property'].includes(p.name)) return;
      }
      if (rule.selector.includes(':root') || rule.selector.includes(ROOT) || rule.selector.startsWith(PREFIX)) return;
      rule.selectors = rule.selectors.map((s) => `${PREFIX}${s}`);
    },
  };
}
prefixUtilities.postcss = true;

const source = readFileSync(input, 'utf8').replace('/* PREFLIGHT */', preflight);
const built = await postcss([tailwind({ optimize: false })]).process(source, { from: input, to: output });
const result = await postcss([prefixUtilities()]).process(built.css, { from: output, to: output });
const minified = transformCss({
  filename: 'styles.css',
  code: Buffer.from(result.css, 'utf8'),
  minify: true,
});
if (minified.warnings.length > 0) {
  throw new Error(`styles.mjs: lightningcss warnings:\n${minified.warnings.map((w) => w.message).join('\n')}`);
}
const css = minified.code.toString('utf8');
mkdirSync(fileURLToPath(new URL('../dist', import.meta.url)), { recursive: true });
writeFileSync(output, `/* postext-sandbox styles (Tailwind CSS ${require('tailwindcss/package.json').version}, MIT) */\n${css}`);
console.log(`dist/styles.css: ${(css.length / 1024).toFixed(0)} KB`);
