import fs from "node:fs";
import path from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { composePen, variantFor } from "./compose.ts";
import { docLinkExists } from "./docLinks.ts";
import { fontFamilies, penFonts } from "./detect.ts";
import { previewDraftsAllowed, readReleasedEngine } from "./lint.ts";
import { COOKBOOK_DIR } from "./paths.ts";
import { getAllRecipes, getRecipe, getVisibleRecipes, neighbours, neighboursIn, recipeHref, showDrafts, sortContents, writeupFor } from "./recipes.ts";
import { loadRegistry } from "./registry.ts";
import { sectionFor, splitSections, stepTitles } from "./sections.ts";
import { listRecipeSlugs, readKit, readRecipeMeta, readRecipeSources } from "./sources.ts";
import type { Locale, RecipeMeta, Registry, SectionId, Taxonomy } from "./types.ts";
import { LOCALES } from "./types.ts";
import {
  RECIPE_SCHEMA,
  compareSemVer,
  fixedGaps,
  fixedNotes,
  gotchaRetired,
  previewDraft,
  recipeSchemaJson,
  schemaErrors,
  shownGotchas,
  unquotedFrontmatter,
  validateFrontmatter,
  validateRecipeMeta,
  validateRecipeSet,
  validateSlug,
} from "./validate.ts";
import { parseWriteup, readWriteup, writeupRefs } from "./writeup.ts";

// ─── Fixtures ───────────────────────────────────────────────────────────────

const L = (en: string, es = `${en} (es)`, zh = `${en} (zh)`, ca = `${en} (ca)`, ar = `${en} (ar)`, ja = `${en} (ja)`, pt = `${en} (pt)`, fr = `${en} (fr)`, de = `${en} (de)`, it = `${en} (it)`, el = `${en} (el)`, ru = `${en} (ru)`) => ({ en, es, ca, zh, ar, ja, pt, fr, de, it, el, ru });
const HEADINGS = {
  build: L("What you'll build", "Lo que vas a componer", "成品一览", "Què compondràs", "ما الذي ستنضده", "できあがり", "O que você vai compor", "Ce que vous allez composer", "Was Sie setzen", "Che cosa comporrai", "Τι θα στοιχειοθετήσετε", "Что получится"),
  short: L("The short answer", "La respuesta corta", "简短回答", "La resposta curta", "الجواب المختصر", "手短な答え", "A resposta curta", "La réponse courte", "Die kurze Antwort", "La risposta breve", "Η σύντομη απάντηση", "Короткий ответ"),
  ingredients: L("Ingredients", "Ingredientes", "用料", "Ingredients", "المكونات", "材料", "Ingredientes", "Ingrédients", "Zutaten", "Ingredienti", "Υλικά", "Ингредиенты"),
  method: L("Method", "Elaboración", "做法", "Elaboració", "طريقة التحضير", "作り方", "Preparo", "Préparation", "Zubereitung", "Preparazione", "Προετοιμασία", "Порядок работы"),
  whole: L("The whole recipe", "La receta completa", "完整食谱", "La recepta completa", "الوصفة كاملة", "レシピの全体", "A receita completa", "La recette complète", "Das ganze Rezept", "La ricetta completa", "Η πλήρης συνταγή", "Рецепт целиком"),
  variations: L("Variations", "Variantes", "变化", "Variants", "تنويعات", "アレンジ", "Variações", "Variantes", "Varianten", "Varianti", "Παραλλαγές", "Варианты"),
  pitfalls: L("Pitfalls", "Errores frecuentes", "常见问题", "Errors freqüents", "أخطاء شائعة", "よくあるつまずき", "Erros comuns", "Erreurs fréquentes", "Häufige Fehler", "Errori frequenti", "Συνήθη λάθη", "Частые ошибки"),
  credits: L("Credits", "Créditos", "致谢", "Crèdits", "الحقوق", "クレジット", "Créditos", "Crédits", "Nachweise", "Crediti", "Ευχαριστίες", "Источники и лицензии"),
} satisfies Record<SectionId, Record<Locale, string>>;

/** Just the registry tables validateRecipeMeta reads. */
const REGISTRY = {
  taxonomy: { sections: HEADINGS },
  features: { "heading-styles": {}, "palette-links": {}, "bleed-anchor": {} },
  questions: { Q28: {}, Q29: {} },
  gaps: { footnotes: {} },
  gotchas: { "headings-drop-h1-break": {} },
  warnings: { headingSpanWithoutBreak: {}, calloutOverflow: {} },
} as unknown as Registry;

function fixtureMeta(): RecipeMeta {
  return {
    $schema: "../recipe.schema.json",
    schemaVersion: 1,
    number: 9,
    status: "published",
    chapter: "headings",
    order: 30,
    level: 2,
    genres: ["magazine"],
    outputs: ["canvas", "pdf"],
    features: { primary: ["heading-styles"], also: ["palette-links", "bleed-anchor"] },
    answers: ["Q29", "Q28"],
    gotchas: ["headings-drop-h1-break"],
    explainsWarnings: ["headingSpanWithoutBreak"],
    engine: { postext: "1.4.1", postextPdf: "1.4.1" },
    kit: ["core", "fonts", "viewer", "pdf", "images"],
    sample: { locales: ["en", "es"] },
    capture: { hero: [2, 3], card: "spread" },
    downloads: { pdf: true },
    credits: {
      authors: [{ name: "Ignacio Ferro", github: "drnachio" }],
      text: [{ what: L("Article text", "Texto del artículo"), who: "ESO", source: "https://www.eso.org/", license: "CC-BY-4.0" }],
      images: [{ what: L("Opener photo"), who: "ESO/VPHAS+", license: "CC-BY-4.0", file: "lagoon-2400.jpg" }],
      fonts: [{ family: "Newsreader", license: "OFL-1.1" }],
    },
    license: { code: "MIT", content: "CC-BY-4.0" },
    created: "2026-10-02",
    updated: "2026-10-02",
  };
}

const validate = (meta: unknown, slug = "magazine-photo-opener", knownSlugs = ["magazine-photo-opener", "other-recipe"]) =>
  validateRecipeMeta(meta, slug, REGISTRY, { knownSlugs, released: { postext: "1.4.1", postextPdf: "1.4.1" } });

// ─── recipe.json validation ─────────────────────────────────────────────────

describe("validateRecipeMeta (fixture)", () => {
  it("accepts the spec's worked example", () => {
    expect(validate(fixtureMeta())).toEqual([]);
    expect(schemaErrors(fixtureMeta(), RECIPE_SCHEMA)).toEqual([]);
  });

  it("takes a folio colour as Folio does, a hex or a ColorValue, and flags what Folio rejects (#1582)", () => {
    const withFolio = (folio: unknown) => schemaErrors({ ...fixtureMeta(), folio }, RECIPE_SCHEMA);
    expect(withFolio({ surface: { type: "plain", color: "#7a6a58" } })).toEqual([]);
    expect(withFolio({ surface: { type: "plain", color: { hex: "#7a6a58", model: "cmyk", cmyk: { c: 0, m: 10, y: 30, k: 55 } } }, paper: { shade: { hex: "#f3ead8", model: "hex" } } })).toEqual([]);
    expect(withFolio({ surface: { type: "concrete" } })).not.toEqual([]);
    expect(withFolio({ surface: { color: { model: "hex" } } })).not.toEqual([]);
    expect(withFolio({ binding: { coverColor: "red" } })).not.toEqual([]);
  });

  it("reports schema errors with their paths", () => {
    const meta = { ...fixtureMeta(), level: 4, genres: [], extra: true } as unknown;
    const errors = validate(meta);
    expect(errors).toContain("level: must be one of 1, 2, 3 (got 4)");
    expect(errors).toContain("genres: must have at least 1 item");
    expect(errors).toContain("extra: is not a known property");
  });

  it("rejects NC and ND licences, and CC BY-SA outside text", () => {
    const meta = fixtureMeta();
    meta.credits.text[0].license = "CC-BY-NC-4.0" as never;
    meta.credits.images[0].license = "CC-BY-SA-4.0";
    const errors = validate(meta);
    expect(errors.some((e) => e.startsWith('credits.text[0].license: "CC-BY-NC-4.0" is not allowed'))).toBe(true);
    expect(errors.some((e) => e.startsWith("credits.text[0].license: must be one of"))).toBe(false);
    expect(errors).toContain("credits.images[0].license: CC-BY-SA-4.0 is allowed for sample text only (credits.text)");
    const sa = fixtureMeta();
    sa.credits.text[0].license = "CC-BY-SA-4.0";
    expect(validate(sa)).toEqual([]);
  });

  it("takes the figures of a book of paintings in capture.expect (#985)", () => {
    const ok = fixtureMeta();
    ok.capture.expect = { imageMb: 1.35, cardKb: { card: 110, og: 100 } };
    expect(validate(ok)).toEqual([]);
    for (const [stated, message] of [
      [{ imageMb: 0.9 }, "capture.expect.imageMb: the default warning starts at 0.9 MB; state a figure above it or leave it out"],
      [{ imageMb: 2.5 }, "capture.expect.imageMb: must be ≤ 2"],
      [{ imageMb: "1.4" }, "capture.expect.imageMb: must be of type number"],
      [{ cardKb: { card: 90 } }, "capture.expect.cardKb.card: the aim is already 90 KB; state a figure above it or leave it out"],
      [{ cardKb: { card480: 30 } }, "capture.expect.cardKb.card480: the aim is already 35 KB; state a figure above it or leave it out"],
      [{ cardKb: {} }, "capture.expect.cardKb: omit it rather than leave it empty"],
      [{ cardKb: { poster: 200 } }, "capture.expect.cardKb.poster: is not a known property"],
    ] as const) {
      const meta = fixtureMeta() as unknown as { capture: { expect: unknown } };
      meta.capture.expect = stated;
      expect(validate(meta), JSON.stringify(stated)).toContain(message);
    }
  });

  it("takes one recorded build or several for capture.doc", () => {
    for (const doc of ["first", "last", 2, ["first", "last"], [0, 1, 3]] as const) {
      const meta = fixtureMeta();
      meta.capture.doc = doc as RecipeMeta["capture"]["doc"];
      expect(validate(meta), JSON.stringify(doc)).toEqual([]);
    }
    for (const doc of [[], ["first", "first"], ["middle"], [-1]]) {
      const meta = fixtureMeta() as unknown as { capture: { doc: unknown } };
      meta.capture.doc = doc;
      expect(validate(meta).some((e) => e.startsWith("capture.doc")), JSON.stringify(doc)).toBe(true);
    }
  });

  it("takes one of the capture.doc builds for capture.sandbox (#690)", () => {
    for (const sandbox of ["first", "last", 0, 1] as const) {
      const meta = fixtureMeta();
      meta.capture.doc = ["first", "last"];
      meta.capture.sandbox = sandbox;
      expect(validate(meta), JSON.stringify(sandbox)).toEqual([]);
    }
    const past = fixtureMeta();
    past.capture.doc = [0, 1, 2];
    past.capture.sandbox = 3;
    expect(validate(past)).toContain("capture.sandbox: no build 3 in capture.doc, which lists 3 (0–2)");
    const single = fixtureMeta();
    single.capture.sandbox = "last";
    expect(validate(single)).toContain("capture.sandbox: chooses among the builds of a capture.doc list; capture.doc names one build");
    single.capture.doc = ["last"];
    expect(validate(single)).toContain("capture.sandbox: chooses among the builds of a capture.doc list; capture.doc lists one build");
    const wrong = fixtureMeta() as unknown as { capture: { doc: unknown; sandbox: unknown } };
    wrong.capture.doc = ["first", "last"];
    wrong.capture.sandbox = "middle";
    expect(validate(wrong).some((e) => e.startsWith("capture.sandbox"))).toBe(true);
  });

  it("checks slugs", () => {
    expect(validateSlug("a-z")).toEqual(['slug "a-z" is reserved']);
    expect(validateSlug("ab")).toEqual(['slug "ab" must have 3–48 characters']);
    expect(validateSlug("Bad_Slug")).toContain('slug "Bad_Slug" must be lowercase words joined by hyphens');
    expect(validate(fixtureMeta(), "catalog")).toContain('recipe folder: slug "catalog" is reserved');
  });

  it("checks registry ids and other recipes", () => {
    const meta = fixtureMeta();
    meta.features.also.push("nope", "heading-styles");
    meta.answers = ["Q99"];
    meta.related = ["missing-recipe", "magazine-photo-opener"];
    const errors = validate(meta);
    expect(errors).toContain('features.also: unknown feature "nope" (not in cookbook/_registry/features.json)');
    expect(errors).toContain('features.also: "heading-styles" is already primary');
    expect(errors).toContain('answers: unknown question "Q99" (not in cookbook/_registry/questions.json)');
    expect(errors).toContain('related: no recipe "missing-recipe"');
    expect(errors).toContain("related: a recipe cannot relate to itself");
  });

  it("ties the pdf output to postextPdf and the pdf kit block", () => {
    const meta = fixtureMeta();
    delete meta.engine.postextPdf;
    meta.kit = ["core", "fonts", "viewer"];
    const errors = validate(meta);
    expect(errors).toContain('engine.postextPdf: required when outputs include "pdf"');
    expect(errors).toContain('kit: a "pdf" output needs the "pdf" kit block');
    const noPdf = fixtureMeta();
    noPdf.outputs = ["canvas"];
    expect(validate(noPdf)).toEqual(
      expect.arrayContaining([
        'engine.postextPdf: only for recipes whose outputs include "pdf"',
        'kit: the "pdf" block is only for recipes with a "pdf" output',
        'downloads.pdf: needs a "pdf" output',
      ]),
    );
  });

  it("takes the book block or the cjk block, which both declare showBook", () => {
    const meta = fixtureMeta();
    meta.kit = ["core", "fonts", "viewer", "pdf", "arabic", "book"];
    expect(validate(meta).filter((e) => e.startsWith("kit:"))).toEqual([]);
    meta.kit = ["core", "fonts", "viewer", "pdf", "cjk", "arabic", "book"];
    expect(validate(meta)).toContain('kit: list "book" or "cjk", not both (the cjk block carries its own showBook)');
  });

  it("keeps unreleased engines out", () => {
    const meta = fixtureMeta();
    meta.engine.postext = "1.5.0";
    expect(validate(meta)[0]).toMatch(/^engine\.postext: 1\.5\.0 is newer than the released postext 1\.4\.1/);
  });

  it("lets a draft preview the next release on the local engine", () => {
    const released = { postext: "1.8.4", postextPdf: "1.8.4" };
    const draft = { ...fixtureMeta(), status: "draft" as const, engine: { postext: "1.9.0" as const, postextPdf: "1.9.0" as const } };
    const check = (meta: RecipeMeta, preview: boolean) =>
      validateRecipeMeta(meta, "magazine-photo-opener", REGISTRY, { knownSlugs: ["magazine-photo-opener"], released, preview });
    expect(check(draft, true)).toEqual([]);
    expect(check(draft, false)).toEqual([
      "engine.postext: 1.9.0 is newer than the released postext 1.8.4 (keep the recipe a draft and preview it with --engine local until the release)",
      "engine.postextPdf: 1.9.0 is newer than the released postext-pdf 1.8.4 (keep the recipe a draft and preview it with --engine local until the release)",
    ]);
    // A published recipe is captured from npm: never ahead of the release.
    expect(check({ ...draft, status: "published" }, true)[0]).toMatch(/^engine\.postext: 1\.9\.0 is newer than the released postext 1\.8\.4/);
    // The next release, not any version: 2.0.0 is the furthest a preview reaches.
    expect(check({ ...draft, engine: { postext: "2.0.0", postextPdf: "1.9.0" } }, true)).toEqual([]);
    expect(check({ ...draft, engine: { postext: "2.1.0", postextPdf: "1.9.0" } }, true)[0]).toMatch(/^engine\.postext: 2\.1\.0 is past the next release/);
    expect(previewDraft(draft, released)).toBe(true);
    expect(previewDraft({ ...draft, engine: { postext: "1.8.4", postextPdf: "1.8.4" } }, released)).toBe(false);
    expect(previewDraft({ ...draft, status: "published" }, released)).toBe(false);
    // The repository tests take such a draft only on request: in develop a
    // draft pins a released engine and has its capture (#201).
    expect(previewDraftsAllowed({})).toBe(false);
    expect(previewDraftsAllowed({ COOKBOOK_PREVIEW: "true" })).toBe(false);
    expect(previewDraftsAllowed({ COOKBOOK_PREVIEW: "1" })).toBe(true);
  });

  it("checks the capture settings", () => {
    const meta = fixtureMeta();
    meta.capture = { hero: [3, 5], card: "loupe", pages: [1, 2], selector: "#pages" };
    const errors = validate(meta);
    expect(errors).toContain("capture.hero: a spread is two facing pages, [verso, verso + 1]; got [3, 5]");
    expect(errors).toContain('capture.focus: required for card "loupe"');
    expect(errors).toContain('capture.selector: only for card "screenshot"');
    expect(errors).toContain("capture.pages: must include the hero page 3");
    // Parity needs the book page number, which only the capture knows.
    const offset = fixtureMeta();
    offset.capture = { hero: [1, 2], card: "spread" };
    expect(validate(offset).filter((e) => e.startsWith("capture.hero"))).toEqual([]);
    const crop = fixtureMeta();
    crop.capture = { hero: 1, card: "crop", focus: { page: 1, x: 0.6, y: 0, w: 0.5, h: 0.5 } };
    expect(validate(crop)).toEqual(["capture.focus: x + w must be ≤ 1"]);
  });

  it("checks status, redirects and dates", () => {
    const meta = fixtureMeta();
    meta.status = "retired";
    meta.formerSlugs = ["other-recipe"];
    meta.updated = "2026-10-01";
    const errors = validate(meta);
    expect(errors).toContain('replacedBy: required when status is "retired"');
    expect(errors).toContain('formerSlugs: "other-recipe" is an existing recipe folder');
    expect(errors).toContain("updated: 2026-10-01 is before created (2026-10-02)");
    const bad = fixtureMeta();
    bad.created = "2026-02-30";
    expect(validate(bad)).toContain('created: "2026-02-30" is not a calendar date');
  });

  it("checks rules across recipes", () => {
    const a = fixtureMeta();
    const b = { ...fixtureMeta(), formerSlugs: ["alpha-recipe"] };
    expect(validateRecipeSet([{ slug: "alpha-recipe", meta: a }, { slug: "beta-recipe", meta: b }])).toEqual([
      "beta-recipe: Nº 9 is already used by alpha-recipe",
      'beta-recipe: order 30 in chapter "headings" is already used by alpha-recipe',
      'beta-recipe: former slug "alpha-recipe" is a recipe folder',
    ]);
  });

  it("compares versions", () => {
    expect(compareSemVer("1.4.1", "1.4.1")).toBe(0);
    expect(compareSemVer("1.10.0", "1.9.9")).toBe(1);
    expect(compareSemVer("1.3.9", "1.4.0")).toBe(-1);
  });

  it("shows a fixed pitfall only on a recipe pinned below the fix (#641)", () => {
    const gotchas = {
      "nbsp-breaks": { fixedIn: "1.5.0" },
      "fonts-first": {},
      "later-fix": { fixedIn: "1.19.0" },
    } as unknown as Registry["gotchas"];
    const listed = ["nbsp-breaks", "fonts-first", "later-fix", "not-in-the-registry"];
    const at = (postext: string) => shownGotchas({ gotchas: listed, engine: { postext } } as unknown as RecipeMeta, gotchas);
    // Written for 1.4.1: the pitfall is why its script looks as it does.
    expect(at("1.4.1")).toEqual(listed);
    // At the fix or later it no longer applies; an open one always does.
    expect(at("1.5.0")).toEqual(["fonts-first", "later-fix", "not-in-the-registry"]);
    expect(at("1.10.2")).toEqual(["fonts-first", "later-fix", "not-in-the-registry"]);
    expect(at("1.19.0")).toEqual(["fonts-first", "not-in-the-registry"]);
    expect(shownGotchas({ engine: { postext: "1.24.0" } } as unknown as RecipeMeta, gotchas)).toEqual([]);
    expect(gotchaRetired({ fixedIn: "1.5.0" }, "1.5.0")).toBe(true);
    expect(gotchaRetired({ fixedIn: "1.5.0" }, "1.4.9")).toBe(false);
    expect(gotchaRetired({}, "9.0.0")).toBe(false);
    expect(gotchaRetired({ fixedIn: "1.5.0" }, undefined)).toBe(false);
  });

  it("finds the notes about pitfalls fixed at or before the pin (#641)", () => {
    const gotchas = {
      "nbsp-breaks": { followup: "EF-66", fixedIn: "1.5.0" },
      "worker-cdn-origin": { followup: "EF-35", fixedIn: "1.5.0" },
      "worker-own-fonts": { followup: "EF-35" },
      "style-inherits-break": { followup: "EF-60" },
      "fonts-first": {},
    } as unknown as Registry["gotchas"];
    const meta = (postext: string) => ({
      engine: { postext },
      gotchas: ["nbsp-breaks", "fonts-first", "worker-own-fonts"],
      workarounds: [
        { followup: "EF-66", package: "postext", note: "a no-break space still breaks" },
        { followup: "EF-60", package: "postext", note: "documented behaviour" },
        { followup: "EF-35", package: "postext", note: "the worker starts from a blob" },
        { package: "postext", note: "no follow-up" },
        { followup: "EF-999", package: "postext", note: "no pitfall names it" },
      ],
    }) as unknown as RecipeMeta;
    // Pinned below the fix: the notes describe the engine the recipe was written for.
    expect(fixedNotes(meta("1.4.1"), gotchas)).toEqual([]);
    const found = fixedNotes(meta("1.19.1"), gotchas);
    expect(found.map((n) => [n.at, n.kind, n.followup, n.pitfalls, n.open])).toEqual([
      ["gotchas", "gotcha", undefined, ["nbsp-breaks"], []],
      ["workarounds[0]", "workaround", "EF-66", ["nbsp-breaks"], []],
      // A partial fix: the note may be about the half that still applies.
      ["workarounds[2]", "workaround", "EF-35", ["worker-cdn-origin"], ["worker-own-fonts"]],
    ]);
    expect(found[0].message).toBe('gotchas: "nbsp-breaks" is fixed in postext 1.5.0 and this recipe pins 1.19.1: take it out of the list');
    expect(found[1].message).toBe(
      'workarounds[0] (EF-66): its follow-up is fixed in postext 1.5.0 (pitfall "nbsp-breaks") and this recipe pins 1.19.1: ' +
        'delete the note, or keep what is a design choice today without "followup"',
    );
    expect(found[2].message).toContain('"worker-own-fonts" (same follow-up) still applies');
    // --as-of reads an older recipe as of the release a clean-up targets.
    expect(fixedNotes(meta("1.4.1"), gotchas, "1.24.0").map((n) => n.at)).toEqual(["gotchas", "workarounds[0]", "workarounds[2]"]);
    expect(fixedNotes(meta("1.4.1"), gotchas, "1.24.0")[0].message).toContain("the recipe is read as of 1.24.0");
    expect(fixedNotes(meta("1.19.1"), gotchas, "1.4.0")).toEqual(found);
  });

  it("finds the gaps closed at or before the pin (#641)", () => {
    const gaps = {
      "three-columns": { fixedIn: "1.18.0" },
      "pdf-x": { fixedIn: "1.22.0" },
      "pipe-tables": {},
    } as unknown as Registry["gaps"];
    const meta = (postext: string) => ({ engine: { postext }, gaps: ["three-columns", "pipe-tables", "pdf-x", "not-in-the-registry"] }) as unknown as RecipeMeta;
    // Pinned below the fix: the recipe still takes the way round.
    expect(fixedGaps(meta("1.17.3"), gaps)).toEqual([]);
    expect(fixedGaps(meta("1.18.0"), gaps)).toEqual([
      { gap: "three-columns", fixedIn: "1.18.0", message: 'gaps: "three-columns" is closed in postext 1.18.0 and this recipe pins 1.18.0: take it out of the list' },
    ]);
    // An open gap stays whatever the pin.
    expect(fixedGaps(meta("1.25.0"), gaps).map((g) => g.gap)).toEqual(["three-columns", "pdf-x"]);
    expect(fixedGaps(meta("1.4.1"), gaps, "1.22.0").map((g) => g.message)).toEqual([
      'gaps: "three-columns" is closed in postext 1.18.0 and the recipe is read as of 1.22.0: take it out of the list',
      'gaps: "pdf-x" is closed in postext 1.22.0 and the recipe is read as of 1.22.0: take it out of the list',
    ]);
    expect(fixedGaps(meta("1.25.0"), gaps, "1.4.0").map((g) => g.gap)).toEqual(["three-columns", "pdf-x"]);
    expect(fixedGaps({ engine: { postext: "1.25.0" } } as unknown as RecipeMeta, gaps)).toEqual([]);
    expect(fixedGaps(meta("1.25.0"), undefined)).toEqual([]);
  });

  it("no recipe lists a gap closed at or before its pin (#641)", () => {
    const { gaps } = loadRegistry();
    const listed = listRecipeSlugs().flatMap((slug) => fixedGaps(readRecipeMeta(slug), gaps).map((g) => `${slug}: ${g.message}`));
    expect(listed).toEqual([]);
  });
});

// ─── Write-ups ──────────────────────────────────────────────────────────────

const WRITEUP = [
  "---",
  'title: "Magazine opener on a full-bleed photo"',
  'summary: "A heading style whose opener is a bleed photo plus kicker, headline and standfirst from attributes."',
  'aliases: ["article opener", "standfirst"]',
  "pageNotes:",
  '  "3": "The standfirst sits over the photo."',
  "---",
  "",
  "## What you'll build",
  "",
  "A magazine opener. See [heading styles](/en/docs/configuration#table-style).",
  "",
  "## Method",
  "",
  "### 1 · The photo is a page element",
  '<Excerpt region="photo" />',
  "",
  "```js",
  "## Not a heading",
  "```",
  "",
  "### 2 · Attributes carry the text",
  '<Excerpt region="answer" /> <Gotcha id="headings-drop-h1-break" /> <PageRef page={3}>the opener</PageRef>',
  "",
  "## Pitfalls",
  "",
  '<RecipeLink slug="other-recipe">Another</RecipeLink>',
  "",
].join("\n");

describe("write-ups", () => {
  it("parses frontmatter and splits the template", () => {
    const writeup = parseWriteup(WRITEUP, "en", HEADINGS);
    expect(writeup.issues).toEqual([]);
    expect(writeup.frontmatter).toEqual({
      title: "Magazine opener on a full-bleed photo",
      summary: "A heading style whose opener is a bleed photo plus kicker, headline and standfirst from attributes.",
      aliases: ["article opener", "standfirst"],
      pageNotes: { "3": "The standfirst sits over the photo." },
    });
    expect(Object.keys(writeup.sections)).toEqual(["build", "method", "pitfalls"]);
    expect(writeup.sections.method).toContain("## Not a heading");
    expect(stepTitles(writeup.body)).toEqual(["The photo is a page element", "Attributes carry the text"]);
  });

  it("collects component references and links", () => {
    expect(writeupRefs(parseWriteup(WRITEUP, "en", HEADINGS).body)).toEqual({
      excerpts: ["photo", "answer"],
      gotchas: ["headings-drop-h1-break"],
      features: [],
      recipes: ["other-recipe"],
      pages: [3],
      links: ["/en/docs/configuration#table-style"],
    });
  });

  it("flags template drift", () => {
    const body = [
      "Stray intro.",
      "## Method",
      "Steps.",
      "## What you'll build",
      "Text.",
      "## The short answer",
      "## Extras",
      "## Method",
    ].join("\n");
    const { issues, order } = splitSections(body, HEADINGS, "en");
    expect(order).toEqual(["method", "build"]);
    expect(issues).toEqual([
      'line 4: "## What you\'ll build" must come before "Method"',
      'line 6: "## The short answer" is generated from the recipe files; do not write it',
      'line 7: "## Extras" is not a section of the template ("What you\'ll build", "Method", "Variations", "Pitfalls")',
      'line 8: "## Method" appears twice',
      "text before the first H2 is ignored; move it into a section",
    ]);
    expect(splitSections("## Variations\nx", HEADINGS, "es").issues).toContain(
      'line 1: "## Variations" is not a section of the template ("Lo que vas a componer", "Elaboración", "Variantes", "Errores frecuentes")',
    );
    expect(sectionFor("Elaboración", HEADINGS, "es")).toBe("method");
  });

  it("validates frontmatter values and quoting", () => {
    expect(validateFrontmatter({ title: "x".repeat(61), summary: "Too short.", color: "red" }, "es")).toEqual([
      'es.mdx: frontmatter "title" must have at most 60 characters (has 61)',
      'es.mdx: frontmatter "summary" must have 60–160 characters (has 10)',
      'es.mdx: unknown frontmatter key "color"',
    ]);
    const source = ["---", "title: Bare: value", 'aliases: ["a", b]', "pageNotes:", "  3: bare", 'summary: "ok"', "---", ""].join("\n");
    expect(unquotedFrontmatter(source, "en.mdx")).toEqual([
      'en.mdx: frontmatter line 2: quote the value ("…")',
      'en.mdx: frontmatter line 3: quote every list item ("…")',
      'en.mdx: frontmatter line 5: quote the value ("…")',
    ]);
  });

  it("reads a Chinese write-up against the Chinese headings and bounds", () => {
    const source = [
      "---",
      'title: "整页出血照片上的杂志开篇"',
      'summary: "一种标题样式：开篇是一张出血照片，眉题、主标题和导语都取自属性。"',
      "---",
      "",
      "## 成品一览",
      "",
      "一个杂志开篇，见[标题样式](/zh/docs/configuration#table-style)。",
      "",
      "## 做法",
      "",
      "### 1、照片是页面元素",
      '<Excerpt region="photo" />',
      "",
      "## 常见问题",
      "",
    ].join("\n");
    const writeup = parseWriteup(source, "zh", HEADINGS);
    expect(writeup.issues).toEqual([]);
    expect(Object.keys(writeup.sections)).toEqual(["build", "method", "pitfalls"]);
    expect(stepTitles(writeup.body)).toEqual(["照片是页面元素"]);
    expect(writeupRefs(writeup.body).links).toEqual(["/zh/docs/configuration#table-style"]);
    expect(sectionFor("做法", HEADINGS, "zh")).toBe("method");
    expect(splitSections("## Method\nx", HEADINGS, "zh").issues[0]).toBe(
      'line 1: "## Method" is not a section of the template ("成品一览", "做法", "变化", "常见问题")',
    );
    // A Chinese character carries two or three Latin letters' worth: half the bounds.
    expect(validateFrontmatter({ title: "字".repeat(31), summary: "字".repeat(19) }, "zh")).toEqual([
      'zh.mdx: frontmatter "title" must have at most 30 characters (has 31)',
      'zh.mdx: frontmatter "summary" must have 20–90 characters (has 19)',
    ]);
    expect(validateFrontmatter({ title: "标题", summary: "字".repeat(40), description: "字".repeat(60) }, "zh")).toEqual([]);
    // Japanese mixes kanji and kana: bounds a little above the Chinese ones.
    expect(validateFrontmatter({ title: "字".repeat(37), summary: "字".repeat(24), question: "字".repeat(66) }, "ja")).toEqual([
      'ja.mdx: frontmatter "title" must have at most 36 characters (has 37)',
      'ja.mdx: frontmatter "summary" must have 25–110 characters (has 24)',
      'ja.mdx: frontmatter "question" must have at most 65 characters (has 66)',
    ]);
    expect(validateFrontmatter({ title: "見出し", summary: "字".repeat(60), plain: "字".repeat(140), description: "字".repeat(50) }, "ja")).toEqual([]);
    expect(sectionFor("作り方", HEADINGS, "ja")).toBe("method");
  });
});

describe("writeupFor", () => {
  const writeup = (locale: Locale) => ({ locale, frontmatter: { title: locale, summary: "" }, body: "", sections: {} });

  it("falls back to English while a translation is missing", () => {
    expect(writeupFor({ writeups: { en: writeup("en"), es: writeup("es") } }, "zh")?.locale).toBe("en");
    expect(writeupFor({ writeups: { en: writeup("en"), es: writeup("es"), zh: writeup("zh") } }, "zh")?.locale).toBe("zh");
    expect(writeupFor({ writeups: { es: writeup("es") } }, "zh")?.locale).toBe("es");
    expect(writeupFor({ writeups: {} }, "zh")).toBeNull();
  });
});

// ─── The loader ─────────────────────────────────────────────────────────────

describe("loader helpers", () => {
  const taxonomy = {
    parts: [{ id: "page" }, { id: "book" }, { id: "practice" }],
    chapters: [
      { id: "page", number: 1, part: "page" },
      { id: "headings", number: 3, part: "page" },
      { id: "tables", number: 8, part: "book" },
    ],
  } as unknown as Taxonomy;
  const r = (slug: string, chapter: RecipeMeta["chapter"], order: number) => ({ slug, meta: { chapter, order } });

  it("sorts in contents order and finds neighbours", () => {
    const list = sortContents([r("t-10", "tables", 10), r("h-20", "headings", 20), r("h-10", "headings", 10), r("p-50", "page", 50)], taxonomy);
    expect(list.map((x) => x.slug)).toEqual(["p-50", "h-10", "h-20", "t-10"]);
    expect(neighboursIn(list, "h-10")).toEqual({ prev: list[0], next: list[2] });
    expect(neighboursIn(list, "p-50").prev).toBeNull();
    expect(neighboursIn(list, "nope")).toEqual({ prev: null, next: null });
  });

  it("builds hrefs and follows the drafts rule", () => {
    expect(recipeHref("magazine-photo-opener")).toBe("/cookbook/magazine-photo-opener");
    expect(recipeHref("magazine-photo-opener", "es")).toBe("/es/cookbook/magazine-photo-opener");
    expect(showDrafts()).toBe(true); // vitest runs with NODE_ENV=test
  });

  it("loads the recipes on disk (or none)", () => {
    const visible = getVisibleRecipes();
    expect(getAllRecipes({ includeDrafts: true })).toEqual(visible);
    expect(visible.every((recipe) => recipe.meta.status !== "retired")).toBe(true);
    for (const recipe of visible) {
      expect(getRecipe(recipe.slug)).toBe(recipe);
      const { prev, next } = neighbours(recipe.slug);
      if (prev) expect(neighbours(prev.slug).next).toBe(recipe);
      if (next) expect(neighbours(next.slug).prev).toBe(recipe);
    }
    expect(getRecipe("no-such-recipe")).toBeNull();
  });
});

// ─── cookbook/<slug>/ ───────────────────────────────────────────────────────

describe("recipe folders", () => {
  const slugs = listRecipeSlugs();
  const released = readReleasedEngine();
  const metas = slugs.map((slug) => ({ slug, meta: readRecipeMeta(slug) }));
  let registry: Registry;
  beforeAll(() => {
    if (slugs.length) registry = loadRegistry();
  });

  it("have valid recipe.json files", () => {
    const errors = metas.flatMap(({ slug, meta }) =>
      // Only with COOKBOOK_PREVIEW=1 may a draft preview the next release.
      validateRecipeMeta(meta, slug, registry, { knownSlugs: slugs, released, preview: previewDraftsAllowed() }).map((e) => `${slug}: ${e}`),
    );
    expect([...errors, ...validateRecipeSet(metas)]).toEqual([]);
  });

  it("match the generated recipe.schema.json", () => {
    const file = path.join(COOKBOOK_DIR, "recipe.schema.json");
    if (!slugs.length && !fs.existsSync(file)) return;
    expect(fs.existsSync(file) ? fs.readFileSync(file, "utf-8") : "missing: run `pnpm cookbook schema`").toBe(recipeSchemaJson());
  });

  it("have every write-up, following the template", () => {
    const problems: string[] = [];
    for (const { slug, meta } of metas) {
      const excerpts: Partial<Record<Locale, string>> = {};
      for (const locale of LOCALES) {
        const writeup = readWriteup(slug, locale, registry.taxonomy.sections);
        if (!writeup) {
          problems.push(`${slug}: ${locale}.mdx is missing`);
          continue;
        }
        problems.push(...writeup.issues.map((issue) => `${slug}: ${issue}`));
        const refs = writeupRefs(writeup.body);
        excerpts[locale] = refs.excerpts.join(", ");
        const pen = composePen(readRecipeSources(slug), meta, variantFor(meta, locale), { kit: readKit() });
        for (const region of refs.excerpts) if (!pen.ranges.regions[region]) problems.push(`${slug}: ${locale}.mdx: no #region ${region}`);
        for (const id of refs.gotchas) if (!registry.gotchas[id]) problems.push(`${slug}: ${locale}.mdx: unknown gotcha ${id}`);
        for (const id of refs.features) if (!registry.features[id]) problems.push(`${slug}: ${locale}.mdx: unknown feature ${id}`);
        for (const other of refs.recipes) if (!slugs.includes(other)) problems.push(`${slug}: ${locale}.mdx: no recipe ${other}`);
        for (const link of refs.links) {
          if (!link.startsWith(`/${locale}/`)) problems.push(`${slug}: ${locale}.mdx: ${link} has the wrong locale`);
          else if (link.includes("/docs/") && !docLinkExists(link)) problems.push(`${slug}: ${locale}.mdx: ${link} does not resolve`);
        }
      }
      for (const locale of LOCALES) {
        if (excerpts.en !== undefined && excerpts[locale] !== undefined && excerpts[locale] !== excerpts.en) {
          problems.push(`${slug}: <Excerpt> regions differ (en: ${excerpts.en} · ${locale}: ${excerpts[locale]})`);
        }
      }
    }
    expect(problems).toEqual([]);
  });

  it("credit every font family in FONTS, and only those", () => {
    const problems = metas.flatMap(({ slug, meta }) => {
      const families = fontFamilies(penFonts(readRecipeSources(slug).script)).sort();
      const credited = meta.credits.fonts.map((f) => f.family).sort();
      return families.join() === credited.join() ? [] : [`${slug}: FONTS has ${families.join(", ")}; credits.fonts has ${credited.join(", ")}`];
    });
    expect(problems).toEqual([]);
  });
});
