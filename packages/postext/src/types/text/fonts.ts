/** The font file formats a custom font can be given in. */
export type CustomFontFormat = 'woff2' | 'woff' | 'ttf' | 'otf';
/** The style of a custom font's face. */
export type CustomFontStyle = 'normal' | 'italic';

/** A face of a custom font: its weight, style and file. */
export interface CustomFontVariant {
  /** CSS font-weight (100..900). */
  weight: number;
  style: CustomFontStyle;
  /** Identifier of the binary stored out-of-band (IndexedDB). */
  fileId: string;
  format: CustomFontFormat;
  /** Original filename of the uploaded binary. Shown in the sandbox UI
   *  so the user can tell variants apart at a glance. Optional for
   *  backward compatibility with configs saved before this field was
   *  introduced. */
  fileName?: string;
}

/** A font family the document brings with it, and its faces. */
export interface CustomFontFamily {
  /** Family name — used anywhere a Google Font family name would be used. */
  name: string;
  variants: CustomFontVariant[];
  /** False when the family's files may be used to set this document but not
   *  copied out of it — a licensed typeface a bundle is allowed to show but
   *  not to hand on. Rendering and PDF embedding are unaffected; what honours
   *  the flag is whoever writes the files back out (the sandbox's bundle
   *  export drops the family's files and its `fonts[]` entry). Defaults to
   *  true. */
  redistributable?: boolean;
  /** An open family of about the same width that stands in for the faces
   *  this one has no file for (#978): a bundle that leaves a licensed
   *  family's files out names it, and every host sets the missing faces in
   *  it (its cut of the same weight and slant) under this family's name, so
   *  the lines break near where the real face breaks them. The family's own
   *  files win where it has them. The configuration keeps naming this
   *  family: only the font files change. */
  fallback?: string;
}

/**
 * A family set from a variable font at chosen axis values (#2015): a name
 * the styles set text in, as they name any family (`fontFamily`), and the
 * variable family whose files it is set from. The weight still comes from
 * the text (`fontWeight`, bold runs) and the optical size (`opsz`) from
 * the size the text is set at, as CSS sets a variable font, unless `axes`
 * names them. Every host sets the same instance: the canvas declares the
 * files under this name with the axes (`variationSettings`), the text is
 * measured at them, the HTML writes `font-variation-settings`, and the PDF
 * embeds a static instance of the font at each weight and size it sets.
 */
export interface FontVariationFamily {
  /** The name the styles use (`'Roboto Flex Condensed'`). */
  name: string;
  /** The variable family whose files it is set from (`'Roboto Flex'`). */
  family: string;
  /** A named instance of the font (its `fvar` table, as a font menu lists
   *  it: `'Condensed'`, `'SemiExpanded'`): the instance's axis values but
   *  the weight and the optical size, which follow the text. */
  instance?: string;
  /** Axis values by tag, over the instance's: `{ wdth: 75, GRAD: -50 }`.
   *  `wght` pins the weight and `opsz` the optical size, whatever the text
   *  is set in. A value outside an axis's range is held to the range. */
  axes?: Record<string, number>;
}
