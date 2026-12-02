"use client";

import dynamic from "next/dynamic";

// Split into their own chunks: `next/dynamic` renders a chunk's stylesheet
// only where the component renders, while a face declared in the layout
// would put its `@font-face` rules in front of every page.
const CjkFonts = dynamic(() => import("./CjkFonts"));
const ArabicFonts = dynamic(() => import("./ArabicFonts"));
const GreekFonts = dynamic(() => import("./GreekFonts"));
const CyrillicFonts = dynamic(() => import("./CyrillicFonts"));

/** The web fonts for the non-Latin scripts a locale is written in. Other
 *  pages set Han, Arabic or Greek snippets in the system faces globals.css lists, and
 *  Cyrillic ones in the brand faces that have it (Lora, Geist, JetBrains Mono). */
export function ScriptFonts({ locale }: { locale: string }) {
  if (locale === "zh" || locale === "ja") return <CjkFonts />;
  if (locale === "ar") return <ArabicFonts />;
  if (locale === "el") return <GreekFonts />;
  if (locale === "ru") return <CyrillicFonts />;
  return null;
}
