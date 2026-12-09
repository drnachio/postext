/** How postext-epub writes the file (#1882). Layout ignores it; the VDT
 *  carries it (`doc.config.epubGeneration`), and `renderToEpub` takes each
 *  setting from its own options first, then from here (the first
 *  document's, for a book), then from the defaults. */
export interface EpubGenerationConfig {
  /** How the book's pictures go into the EPUB. The PDF keeps the originals. */
  images?: EpubImagesConfig;
  /** The weight report and the store's delivery fee it estimates. */
  delivery?: EpubDeliveryConfig;
}

/** `epubGeneration.images`: pictures made lighter for the EPUB. */
export interface EpubImagesConfig {
  /** Shrink and re-encode the pictures (JPEG, PNG, WebP; GIF and SVG stay
   *  as they are). A picture keeps its original bytes when the new ones
   *  would weigh more. Defaults to false. */
  optimize?: boolean;
  /** The longest side a picture keeps, in pixels; a larger one is scaled
   *  down to it. `0` keeps every size and only re-encodes. Defaults to
   *  2048. */
  maxLongSide?: number;
  /** JPEG quality, 1–100. Defaults to 82. */
  quality?: number;
  /** Write WebP pictures as JPEG (PNG when they have transparency), for
   *  stores and readers that take no WebP (Kindle). Applies even when
   *  `optimize` is off. Defaults to false. */
  convertWebp?: boolean;
}

/** A Kindle store whose delivery fee the report estimates, by the
 *  domain's ending (`com` is amazon.com). */
export type KdpMarketplace =
  | 'com' | 'ca' | 'com.br' | 'com.mx' | 'co.uk' | 'de' | 'fr' | 'es' | 'it' | 'nl' | 'in' | 'co.jp' | 'com.au';

/** `epubGeneration.delivery`: the report of the EPUB's weight and of what
 *  the store keeps for delivering it. On KDP's 70 % royalty option each
 *  sale pays the file's megabytes times the store's rate. */
export interface EpubDeliveryConfig {
  /** Show the report (the Sandbox's EPUB view, the CLI). Defaults to true. */
  report?: boolean;
  /** The store whose rate and currency apply. Defaults to `'com'`
   *  (US$0.15 per MB). */
  marketplace?: KdpMarketplace;
  /** A rate per MB of your own, in the store's currency, over the
   *  marketplace's (the store changes its rates now and then). */
  ratePerMb?: number;
  /** The royalty share the fee applies to, 0–1. Defaults to 0.7. */
  royaltyRate?: number;
  /** The VAT included in the list prices, 0–1 (0.21 for 21 %). The
   *  royalty is computed on the price without it. Defaults to 0. */
  vatRate?: number;
  /** The list prices the report computes the royalty for, in the store's
   *  currency. Defaults to 2.99, 4.99, 9.99 and 12.99. */
  listPrices?: number[];
  /** A weight in MB above which the EPUB gets a warning. `0` warns of
   *  none. Defaults to 0. */
  warnAboveMb?: number;
  /** How many of the heaviest files the report lists. Defaults to 10. */
  heaviest?: number;
}

/** The EPUB settings with every default filled in. */
export interface ResolvedEpubGenerationConfig {
  images: Required<EpubImagesConfig>;
  delivery: Required<Omit<EpubDeliveryConfig, 'ratePerMb'>> & { ratePerMb?: number };
}
