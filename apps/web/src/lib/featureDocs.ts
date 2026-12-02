import { docAnchorPath } from "@/lib/cookbook/docLinks";
import type { DocAnchor, Locale } from "@/lib/cookbook/types";
import { siteLocale } from "@/i18n/locales";

/** The six capability cards of the home page's chapter 2, in display order.
 *  Each entry expects a `<key>Title` and `<key>Description` pair in the
 *  `Features` namespace of both message files. */
export const FEATURE_KEYS = ["justification", "resources", "tables", "singleInk", "math", "output"] as const;

export type FeatureKey = (typeof FEATURE_KEYS)[number];

/** Where each card is explained in the docs: the doc slug and the text of the
 *  section heading in every locale. The anchor is derived from the heading
 *  with the same slugger the doc page uses, so it survives accents and
 *  punctuation; a renamed heading fails `featureDocPath` loudly (and the unit
 *  test) instead of shipping a dead fragment. */
const FEATURE_DOCS: Record<FeatureKey, DocAnchor> = {
  justification: {
    slug: "justification",
    heading: { en: "Knuth-Plass: Seeing the Whole Paragraph", es: "Knuth-Plass: ver el párrafo completo", ca: "Knuth-Plass: veure el paràgraf sencer", zh: "Knuth-Plass：通观整个段落", ar: "Knuth-Plass: النظر إلى الفقرة كاملة", ja: "Knuth-Plass：段落全体を見渡す", pt: "Knuth-Plass: o parágrafo inteiro de uma vez", fr: "Knuth-Plass : voir le paragraphe entier", de: "Knuth-Plass: der Blick auf den ganzen Absatz", it: "Knuth-Plass: vedere l’intero paragrafo", el: "Knuth-Plass: η ματιά σε ολόκληρη την παράγραφο", ru: "Алгоритм Кнута — Пласса: абзац целиком" },
  },
  resources: {
    slug: "document-format-resources",
    heading: { en: "Resources", es: "Recursos", ca: "Recursos", zh: "资源", ar: "الموارد", ja: "リソース", pt: "Recursos", fr: "Ressources", de: "Ressourcen", it: "Risorse", el: "Πόροι", ru: "Ресурсы" },
  },
  tables: {
    slug: "configuration-resources",
    heading: { en: "Table style", es: "Estilo de tablas", ca: "Estil de taules", zh: "表格样式", ar: "نمط الجداول", ja: "表スタイル", pt: "Estilo de tabela", fr: "Style de tableau", de: "Tabellenstil", it: "Stile delle tabelle", el: "Στιλ πίνακα", ru: "Стиль таблицы" },
  },
  singleInk: {
    slug: "configuration-resources",
    heading: { en: "Diagram style", es: "Estilo de diagramas", ca: "Estil dels diagrames", zh: "图示样式", ar: "نمط المخططات", ja: "ダイアグラムスタイル", pt: "Estilo de diagramas", fr: "Style des diagrammes", de: "Diagrammstil", it: "Stile dei diagrammi", el: "Στιλ διαγράμματος", ru: "Стиль схем" },
  },
  math: {
    slug: "document-format-inline",
    heading: { en: "Mathematical formulas", es: "Fórmulas matemáticas", ca: "Fórmules matemàtiques", zh: "数学公式", ar: "الصيغ الرياضية", ja: "数式", pt: "Fórmulas matemáticas", fr: "Formules mathématiques", de: "Mathematische Formeln", it: "Formule matematiche", el: "Μαθηματικοί τύποι", ru: "Математические формулы" },
  },
  output: {
    slug: "architecture",
    heading: { en: "Backend Interface", es: "Interfaz del backend", ca: "Interfície del backend", zh: "后端接口", ar: "واجهة المُخرِجات", ja: "バックエンドインターフェース", pt: "Interface dos renderizadores", fr: "Interface des moteurs de rendu", de: "Backend-Schnittstelle", it: "Interfaccia dei backend", el: "Διεπαφή των backend", ru: "Интерфейс бэкендов" },
  },
};

/** Locale-less docs path (`/docs/<slug>#<anchor>`) of the section that
 *  explains a capability card. */
export function featureDocPath(key: FeatureKey, locale: string): string {
  const anchor = FEATURE_DOCS[key];
  // Unknown locales fall back to the English doc.
  const lang: Locale = siteLocale(locale);
  const path = docAnchorPath(anchor, lang);
  if (!path) {
    const text = anchor.heading[lang];
    throw new Error(`featureDocPath: no "${text}" heading in docs/${anchor.slug}-${locale}.mdx`);
  }
  return path;
}
