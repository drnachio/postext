"use client";

import { Noto_Sans, Noto_Serif } from "next/font/google";

// Greek fallbacks behind the Latin faces (globals.css `--el-*`): Fraunces,
// Lora, Geist and Bricolage have no Greek letters. Noto Serif behind the
// serifs (display and reading), Noto Sans behind the UI sans and the section
// heads. The Greek and Greek Extended subsets only: the Latin letters keep
// the brand faces, and polytonic quotations print.
const notoSerifGreek = Noto_Serif({ subsets: ["greek", "greek-ext"], preload: false });
const notoSansGreek = Noto_Sans({ subsets: ["greek", "greek-ext"], preload: false });

/** The Greek faces of the el pages, loaded through `ScriptFonts`. */
export default function GreekFonts() {
  return (
    <style>{`:root{--font-noto-serif-greek:${notoSerifGreek.style.fontFamily};--font-noto-sans-greek:${notoSansGreek.style.fontFamily}}`}</style>
  );
}
