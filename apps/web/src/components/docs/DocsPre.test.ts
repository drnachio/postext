import { readFileSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import en from "../../../messages/en.json";
import es from "../../../messages/es.json";
import ca from "../../../messages/ca.json";
import de from "../../../messages/de.json";
import el from "../../../messages/el.json";
import fr from "../../../messages/fr.json";
import itMessages from "../../../messages/it.json";
import pt from "../../../messages/pt.json";
import ru from "../../../messages/ru.json";
import zh from "../../../messages/zh.json";
import ja from "../../../messages/ja.json";
import ar from "../../../messages/ar.json";
import { resolveCodeLangLabel } from "./DocsPre";
import { parseBoxGlueSentence } from "./illustrations/justification/BoxGluePenalty";

const ALL_MESSAGES = { en, es, ca, de, el, fr, it: itMessages, pt, ru, zh, ja, ar } as const;
const DOCS_DIR = path.resolve(__dirname, "../../../../../docs");

describe("DocsPre language labels", () => {
  it("uses the localized plainText label for text/txt/plaintext fences across all 12 locales", () => {
    for (const [locale, messages] of Object.entries(ALL_MESSAGES)) {
      const expected = messages.CodeBlock.plainText;
      expect(expected, `${locale}.CodeBlock.plainText`).toBeTruthy();
      expect(resolveCodeLangLabel("text", expected)).toBe(expected);
      expect(resolveCodeLangLabel("txt", expected)).toBe(expected);
      expect(resolveCodeLangLabel("plaintext", expected)).toBe(expected);
      expect(resolveCodeLangLabel("TEXT", expected)).toBe(expected);
    }
    expect(resolveCodeLangLabel("text", en.CodeBlock.plainText)).toBe("Text");
    expect(resolveCodeLangLabel("text", es.CodeBlock.plainText)).toBe("Texto");
  });

  it("keeps standard language labels intact", () => {
    expect(resolveCodeLangLabel("ts", "Text")).toBe("TypeScript");
    expect(resolveCodeLangLabel("typescript", "Text")).toBe("TypeScript");
    expect(resolveCodeLangLabel("md", "Text")).toBe("Markdown");
    expect(resolveCodeLangLabel("markdown", "Text")).toBe("Markdown");
    expect(resolveCodeLangLabel("bash", "Text")).toBe("Shell");
    expect(resolveCodeLangLabel("diff", "Text")).toBe("DIFF");
    expect(resolveCodeLangLabel("", "Text")).toBe("");
  });
});

describe("BoxGluePenalty sentence extraction", () => {
  const localizedExamples: Record<string, string> = {
    en: "The art of typography is old.",
    es: "El arte de la tipografía es antiguo.",
    ca: "L’art de la tipografia és antic.",
    de: "Die Typografie ist alt.",
    el: "Η τέχνη της τυπογραφίας είναι παλιά.",
    fr: "L’art de la typographie est ancien.",
    it: "L’arte della tipografia è antica.",
    pt: "A arte da tipografia é antiga.",
  };

  for (const [locale, expected] of Object.entries(localizedExamples)) {
    it(`extracts the localized sentence from docs/justification-${locale}.mdx`, () => {
      const mdx = readFileSync(path.join(DOCS_DIR, `justification-${locale}.mdx`), "utf8");
      const match = mdx.match(/name="BoxGluePenalty" data='([^']+)'/);
      expect(match, `BoxGluePenalty in justification-${locale}.mdx`).not.toBeNull();
      const labels = JSON.parse(match![1]!) as { exampleLabel: string };
      expect(parseBoxGlueSentence(labels.exampleLabel).join(" ")).toBe(expected);
    });
  }
});
