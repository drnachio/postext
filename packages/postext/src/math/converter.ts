/** Optional TeX converter supplied by a caller of `setTexToOmmlConverter`. */
export interface MathJaxConverter {
  document: {
    convert: (tex: string, options: {
      display: boolean;
      em: number;
      ex: number;
      containerWidth: number;
    }) => unknown;
  };
  adaptor: {
    outerHTML: (node: unknown) => string;
  };
  /** The TeX font's x-height in em (0.442): what one `ex` of MathJax's
   *  SVG sizes stands for. */
  xHeight: number;
}
