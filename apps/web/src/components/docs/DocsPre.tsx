"use client";

import { useRef, useState } from "react";
import { useTranslations } from "next-intl";
import { Check, Copy } from "lucide-react";

const LANG_LABELS: Record<string, string> = {
  ts: "TypeScript",
  typescript: "TypeScript",
  tsx: "TSX",
  js: "JavaScript",
  javascript: "JavaScript",
  jsx: "JSX",
  json: "JSON",
  md: "Markdown",
  markdown: "Markdown",
  mdx: "MDX",
  html: "HTML",
  css: "CSS",
  sh: "Shell",
  bash: "Shell",
  zsh: "Shell",
  yaml: "YAML",
  yml: "YAML",
  xml: "XML",
  svg: "SVG",
  abc: "ABC",
  tex: "LaTeX",
  latex: "LaTeX",
};

const PLAIN_TEXT_LANGS = new Set(["txt", "text", "plaintext"]);

export function resolveCodeLangLabel(rawLang: string, plainTextLabel: string): string {
  const normalized = rawLang.trim().toLowerCase();
  if (!normalized) return "";
  if (PLAIN_TEXT_LANGS.has(normalized)) return plainTextLabel;
  return LANG_LABELS[normalized] ?? normalized.toUpperCase();
}

type PreProps = React.HTMLAttributes<HTMLPreElement> & {
  "data-language"?: string;
  "data-theme"?: string;
};

/** Editorial code plate for MDX fenced blocks: shows the language label when
 *  present and an accessible copy button with a 40px touch target. */
export function DocsPre({ children, ...props }: PreProps) {
  const preRef = useRef<HTMLPreElement>(null);
  const [copied, setCopied] = useState(false);
  const t = useTranslations("CodeBlock");

  const langLabel = resolveCodeLangLabel(props["data-language"] ?? "", t("plainText"));

  const handleCopy = async () => {
    const text = preRef.current?.textContent ?? "";
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      // Clipboard blocked in restricted contexts; ignore silently.
    }
  };

  return (
    <div dir="ltr" className="docs-code-block">
      <div className="docs-code-bar">
        <span className="docs-code-lang">
          {langLabel ? (
            <>
              <span aria-hidden="true" className="docs-code-dot" />
              {langLabel}
            </>
          ) : (
            <span aria-hidden="true" className="docs-code-dots">
              <span className="bg-blue" />
              <span className="bg-gold" />
              <span className="bg-red" />
            </span>
          )}
        </span>
        <button
          type="button"
          onClick={handleCopy}
          aria-label={copied ? t("copiedAriaLabel") : t("copyAriaLabel")}
          aria-live="polite"
          className="docs-code-copy"
          style={{ touchAction: "manipulation" }}
        >
          {copied ? <Check aria-hidden="true" className="size-3.5" /> : <Copy aria-hidden="true" className="size-3.5" />}
          <span>{copied ? t("copied") : t("copy")}</span>
        </button>
      </div>
      <pre ref={preRef} {...props}>
        {children}
      </pre>
    </div>
  );
}
