import { getLocale, getTranslations } from "next-intl/server";
import { abbreviate } from "@/components/brand/abbreviate";
import { ChapterOpener } from "@/components/brand/ChapterOpener";
import { Kicker } from "@/components/brand/Kicker";
import { PageMock } from "../PageMock";
import { siteLocale, type SiteLocale } from "@/i18n/locales";
import { NewTabNote } from "@/components/ui/NewTabNote";

/** The markdown the miniature page is set from, per language. */
const SOURCE: Record<SiteLocale, string> = {
  en: `:::part{number="I" title="Foundations"
  palette="band=#2b4acb"}
:::

# Why Postext {lead="Print typography
spent five centuries…"}

Postext is an **open-source layout
engine** that brings the craft of
print typography to the web, as
:ref{id="fig-flow"} shows.

:::callout{type="try"}
Change a word: the page sets
itself again.
:::`,
  es: `:::part{number="I" title="Fundamentos"
  palette="band=#2b4acb"}
:::

# Por qué Postext {lead="La tipografía
impresa pasó cinco siglos…"}

Postext es un **motor de maquetación
de código abierto** que lleva a la web
el oficio de la tipografía impresa,
como muestra :ref{id="fig-flujo"}.

:::callout{type="try"}
Cambia una palabra: la página
vuelve a componerse.
:::`,
  ca: `:::part{number="I" title="Fonaments"
  palette="band=#2b4acb"}
:::

# Per què Postext {lead="La tipografia
impresa va passar cinc segles…"}

Postext és un **motor de maquetació
de codi obert** que porta al web
l'ofici de la tipografia impresa,
com mostra :ref{id="fig-flux"}.

:::callout{type="try"}
Canvia una paraula: la pàgina
es torna a compondre.
:::`,
  zh: `:::part{number="I" title="基础"
  palette="band=#2b4acb"}
:::

# 为什么需要Postext {lead="印刷排版
用了五个世纪……"}

Postext是一个**开源排版引擎**，
把印刷排版的手艺带到网页上，
如:ref{id="fig-flow"}所示。

:::callout{type="try"}
改一个词，页面就会重新排版。
:::`,
  ar: `:::part{number="I" title="الأسس"
  palette="band=#2b4acb"}
:::

# لماذا Postext {lead="أمضت الطباعة
خمسة قرون…"}

Postext **محرّك إخراج مفتوح
المصدر** ينقل صنعة الطباعة
إلى الويب، كما يبيّن
:ref{id="fig-flow"}.

:::callout{type="try"}
غيّر كلمة واحدة: تُنضَّد
الصفحة من جديد.
:::`,
  ja: `:::part{number="I" title="基礎"
  palette="band=#2b4acb"}
:::

# なぜPostextか {lead="印刷の組版は
五百年をかけて……"}

Postextは**オープンソースの
組版エンジン**です。
:ref{id="fig-flow"}のように、
印刷組版の技をウェブに
もたらします。

:::callout{type="try"}
一語を変えれば、ページが
組み直されます。
:::`,
  pt: `:::part{number="I" title="Fundamentos"
  palette="band=#2b4acb"}
:::

# Por que Postext {lead="A tipografia
impressa passou cinco séculos…"}

O Postext é um **motor de layout
de código aberto** que leva à web
o ofício da tipografia impressa,
como mostra :ref{id="fig-fluxo"}.

:::callout{type="try"}
Mude uma palavra: a página
se compõe de novo.
:::`,
  fr: `:::part{number="I" title="Fondements"
  palette="band=#2b4acb"}
:::

# Pourquoi Postext {lead="La typographie
imprimée a mis cinq siècles…"}

Postext est un **moteur de mise
en page open source** qui apporte
au web le savoir-faire de la
typographie imprimée, comme le
montre :ref{id="fig-flow"}.

:::callout{type="try"}
Changez un mot : la page se
compose de nouveau.
:::`,
  de: `:::part{number="I" title="Grundlagen"
  palette="band=#2b4acb"}
:::

# Warum Postext {lead="Der Buchdruck
hat fünf Jahrhunderte …"}

Postext ist eine **quelloffene
Layout-Engine**, die das Handwerk
der Buchtypografie ins Web bringt,
wie :ref{id="fig-flow"} zeigt.

:::callout{type="try"}
Ändern Sie ein Wort: Die Seite
setzt sich neu.
:::`,
  it: `:::part{number="I" title="Fondamenti"
  palette="band=#2b4acb"}
:::

# Perché Postext {lead="La tipografia
a stampa ha impiegato cinque secoli…"}

Postext è un **motore di
impaginazione open source** che
porta sul web il mestiere della
tipografia a stampa, come mostra
:ref{id="fig-flusso"}.

:::callout{type="try"}
Cambia una parola: la pagina
si ricompone.
:::`,
  el: `:::part{number="I" title="Θεμέλια"
  palette="band=#2b4acb"}
:::

# Γιατί Postext {lead="Η τυπογραφία
πέρασε πέντε αιώνες…"}

Το Postext είναι μια **μηχανή
σελιδοποίησης ανοιχτού κώδικα**
που φέρνει στον ιστό την τέχνη
της τυπογραφίας, όπως δείχνει
η :ref{id="fig-flow"}.

:::callout{type="try"}
Αλλάξτε μια λέξη: η σελίδα
στοιχειοθετείται ξανά.
:::`,
  ru: `:::part{number="I" title="Основы"
  palette="band=#2b4acb"}
:::

# Зачем нужен Postext {lead="Книжная
вёрстка пять веков…"}

Postext — **движок вёрстки
с открытым кодом**, который
приносит в веб мастерство
книжного набора: см.
:ref{id="fig-flow"}.

:::callout{type="try"}
Измените слово: страница
верстается заново.
:::`,
};

const SOURCE_FILE: Record<SiteLocale, string> = {
  en: "chapter-1.md",
  es: "capitulo-1.md",
  ca: "capitol-1.md",
  de: "kapitel-1.md",
  el: "chapter-1.md",
  fr: "chapitre-1.md",
  it: "capitolo-1.md",
  pt: "capitulo-1.md",
  ru: "chapter-1.md",
  zh: "chapter-1.md",
  ja: "chapter-1.md",
  ar: "chapter-1.md",
};

export async function AboutSection() {
  const t = await getTranslations("About");
  const tl = await getTranslations("Landing");
  const pm = await getTranslations("PageMock");
  const body = [1, 2, 3, 4, 5, 6].map((i) => pm(`body${i}`));
  const locale = await getLocale();
  const site = siteLocale(locale);
  const source = SOURCE[site];
  const sourceFile = SOURCE_FILE[site];

  return (
    <section aria-labelledby="about-heading" className="relative">
      <ChapterOpener
        id="about-heading"
        color="blue"
        number="1"
        kicker={`${tl("chapter")} 1 · ${t("eyebrow")}`}
        title={
          <>
            {t("titleLine1")} {t("titleLine2")}
          </>
        }
        lead={t("lead")}
      />

      <div className="mx-auto max-w-6xl px-6 py-14 md:py-20 2xl:max-w-7xl 2xl:px-8 4xl:max-w-[96rem] 4xl:px-12">
        <div className="book-prose two-col reveal text-base leading-[1.75] text-foreground/90">
          <p>{abbreviate(t("paragraph1"), locale, ["css"])}</p>
          <p>
            {abbreviate(t("paragraph2prefix"), locale, ["dom"])}
            <a
              href="https://github.com/chenglou/pretext"
              target="_blank"
              rel="noopener noreferrer"
              className="font-semibold text-brand underline decoration-brand/30 underline-offset-4 hover:decoration-brand"
            >
              {/* A package name: left to right inside an Arabic sentence. */}
              <bdi dir="ltr">{t("pretextLink")}</bdi>
              <NewTabNote />
            </a>
            {t("paragraph2suffix")}
          </p>
        </div>

        <figure className="reveal mt-14 md:mt-16">
          <div className="grid grid-cols-1 items-center gap-10 md:grid-cols-12 md:gap-6">
            <div className="md:col-span-5">
              <Kicker className="mb-3 text-slate">{t("inputLabel")}</Kicker>
              <div className="overflow-hidden rounded-lg border border-rule bg-surface shadow-[0_18px_40px_-28px_rgba(14,16,20,0.4)]">
                <div className="flex items-center gap-2 border-b border-rule bg-surface-2/60 px-4 py-2.5">
                  <span aria-hidden="true" className="flex gap-1.5">
                    <span className="size-2 rounded-full bg-blue" />
                    <span className="size-2 rounded-full bg-gold" />
                    <span className="size-2 rounded-full bg-red" />
                  </span>
                  <span dir="ltr" className="ms-1 font-mono text-[0.72rem] text-slate">{sourceFile}</span>
                </div>
                <pre
                  className="overflow-x-auto p-5 font-mono text-[0.78rem] leading-6 text-foreground/90 2xl:text-sm 2xl:leading-7"
                  aria-label={t("inputAriaLabel")}
                >
                  {source}
                </pre>
              </div>
            </div>
            <div aria-hidden="true" className="hidden justify-center md:col-span-2 md:flex">
              <svg viewBox="0 0 80 24" className="w-20 text-brand rtl:-scale-x-100">
                <path d="M2 12 H70 M60 3 L72 12 L60 21" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
              </svg>
            </div>
            <div className="md:col-span-5">
              <Kicker className="mb-3 text-slate">{t("outputLabel")}</Kicker>
              <div className="mx-auto max-w-sm md:max-w-none">
                <PageMock
                  label={t("outputAriaLabel")}
                  kicker={pm("kicker")}
                  title={pm("title")}
                  lead={pm("lead")}
                  body={body}
                  figureLabel={pm("figureLabel")}
                  figureCaption={pm("figureCaption")}
                  tryTitle={pm("tryTitle")}
                  tryText={pm("tryText")}
                />
              </div>
            </div>
          </div>
          <figcaption className="mt-8 max-w-2xl font-sans text-sm leading-relaxed text-slate">
            <b className="font-bold text-brand">{tl("figure")} 1.1</b> {t("caption")}
          </figcaption>
        </figure>
      </div>
    </section>
  );
}
