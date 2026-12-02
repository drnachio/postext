"use client";

import { Commissioner, Noto_Serif_Display } from "next/font/google";

// Cyrillic faces behind Fraunces and Bricolage Grotesque (globals.css), the
// two brand faces without Cyrillic letters: Noto Serif Display for the
// display serif, Commissioner for the section heads, the faces of the
// guide's Russian edition. Lora, Geist and JetBrains Mono have Cyrillic and
// Cyrillic Extended of their own, so Ukrainian, Serbian or Kazakh samples
// print as well.
const notoSerifDisplay = Noto_Serif_Display({ subsets: ["cyrillic", "cyrillic-ext"], preload: false });
const commissioner = Commissioner({ subsets: ["cyrillic", "cyrillic-ext"], preload: false });

/** The Cyrillic faces of the ru pages, loaded through `ScriptFonts`. */
export default function CyrillicFonts() {
  return (
    <style>{`:root{--font-noto-serif-display-cyrillic:${notoSerifDisplay.style.fontFamily};--font-commissioner-cyrillic:${commissioner.style.fontFamily}}`}</style>
  );
}
