import type { NextConfig } from "next";
import createNextIntlPlugin from "next-intl/plugin";
import fs from "node:fs";
import path from "node:path";

type Redirect = { source: string; destination: string; permanent: boolean };

/** Permanent redirects the Cookbook's recipes ask for: each former slug to
 *  its recipe, and a retired recipe to its replacement (page and `.md`
 *  rendition). Read straight from `cookbook/<slug>/recipe.json`, since the
 *  config loads before the app's modules. */
function recipeRedirects(): Redirect[] {
  const dir = path.join(__dirname, "../../cookbook");
  if (!fs.existsSync(dir)) return [];
  const out: Redirect[] = [];
  const move = (from: string, to: string) => {
    // Only well-formed slugs become path patterns (the validator reports the rest).
    if (![from, to].every((s) => /^[a-z0-9]+(-[a-z0-9]+)*$/.test(s))) return;
    for (const ext of ["", ".md"]) {
      out.push({
        source: `/:locale(en|es|ca|zh|ja|ar|pt|fr|de|it|el|ru)/cookbook/${from}${ext}`,
        destination: `/:locale/cookbook/${to}${ext}`,
        permanent: true,
      });
    }
  };
  for (const slug of fs.readdirSync(dir)) {
    const file = path.join(dir, slug, "recipe.json");
    if (slug.startsWith("_") || !fs.existsSync(file)) continue;
    try {
      const meta = JSON.parse(fs.readFileSync(file, "utf-8")) as {
        status?: string;
        replacedBy?: string;
        formerSlugs?: string[];
      };
      for (const former of meta.formerSlugs ?? []) move(former, slug);
      if (meta.status === "retired" && meta.replacedBy) move(slug, meta.replacedBy);
    } catch {
      // A malformed recipe.json fails `pnpm cookbook lint` and the build's
      // recipe loader; it only loses its redirects here.
    }
  }
  return out;
}

const nextConfig: NextConfig = {
  turbopack: {
    root: path.join(__dirname, "../.."),
  },
  // The Cookbook's modules build their paths from process.cwd() (and an
  // override), which the file tracer cannot narrow: every route importing
  // them would carry public/'s fonts, presets and captures in its server
  // function, growing with each recipe. Those routes are prerendered and
  // public/ is served statically, so no server code reads these at runtime.
  // The same goes for the recipes' own pictures and videos in the repo's
  // cookbook/ (#2225): they tipped [locale]/cookbook/[slug] past Vercel's
  // 250 MB function limit.
  outputFileTracingExcludes: {
    "/*": [
      "public/fonts/**",
      "public/presets/**",
      "public/cookbook/**",
      "../../cookbook/*/assets/**/*.{jpg,jpeg,png,webp,avif,gif,mp4,webm,mov}",
    ],
  },
  // Cookbook media carry a content hash (`?v=<hash8>`, lib/cookbook/images):
  // a versioned URL never changes. Unversioned ones (JSON-LD) revalidate.
  async headers() {
    return [
      // Public books, designs and print profiles an app that installs the
      // Sandbox from npm may load from here (#1938): the guide bundle
      // (`guideBundleUrl`), the showcase presets (`presetSources`), the
      // designs (`designUrls`) and ICC profiles (`outputProfileBaseUrl`),
      // and the configuration's JSON Schema web editors load (#2428).
      {
        source: "/:dir(bundles|presets|designs|icc|schemas)/:path*",
        headers: [{ key: "Access-Control-Allow-Origin", value: "*" }],
      },
      {
        source: "/cookbook/:slug/:variant/:file",
        has: [{ type: "query", key: "v" }],
        headers: [{ key: "Cache-Control", value: "public, max-age=31536000, immutable" }],
      },
    ];
  },
  async redirects() {
    return [
      // The words people guess for the Cookbook.
      {
        source: "/:locale(en|es|ca|zh|ja|ar|pt|fr|de|it|el|ru)/:alias(examples|recipes|recetas|recetario|receptes|receptari|receitas|recettes|rezepte|kochbuch|ricette|ricettario|syntages|syntagologio|retsepty|recepty)",
        destination: "/:locale/cookbook",
        permanent: true,
      },
      ...recipeRedirects(),
    ];
  },
  // Every page has a Markdown rendition at its URL plus `.md` (the llms.txt
  // convention), served by app/md/[locale]/[[...path]]/route.ts.
  async rewrites() {
    return {
      beforeFiles: [
        { source: "/:locale(en|es|ca|zh|ja|ar|pt|fr|de|it|el|ru).md", destination: "/md/:locale" },
        { source: "/:locale(en|es|ca|zh|ja|ar|pt|fr|de|it|el|ru)/:page.md", destination: "/md/:locale/:page" },
        { source: "/:locale(en|es|ca|zh|ja|ar|pt|fr|de|it|el|ru)/docs/:slug.md", destination: "/md/:locale/docs/:slug" },
        { source: "/:locale(en|es|ca|zh|ja|ar|pt|fr|de|it|el|ru)/cookbook/:slug.md", destination: "/md/:locale/cookbook/:slug" },
      ],
      afterFiles: [],
      fallback: [],
    };
  },
};

const withNextIntl = createNextIntlPlugin();
export default withNextIntl(nextConfig);
