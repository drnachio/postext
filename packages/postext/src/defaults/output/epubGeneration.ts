// The EPUB settings (#1882): how pictures go into the file, and the report
// of its weight with the delivery fee a Kindle store keeps per sale.

import type {
  EpubDeliveryConfig,
  EpubGenerationConfig,
  EpubImagesConfig,
  KdpMarketplace,
  ResolvedEpubGenerationConfig,
} from '../../types.js';

export const DEFAULT_EPUB_IMAGES_CONFIG: Required<EpubImagesConfig> = {
  optimize: false,
  maxLongSide: 2048,
  quality: 82,
  convertWebp: false,
};

export const DEFAULT_EPUB_DELIVERY_CONFIG: ResolvedEpubGenerationConfig['delivery'] = {
  report: true,
  marketplace: 'com',
  royaltyRate: 0.7,
  vatRate: 0,
  listPrices: [2.99, 4.99, 9.99, 12.99],
  warnAboveMb: 0,
  heaviest: 10,
};

export const DEFAULT_EPUB_GENERATION_CONFIG: ResolvedEpubGenerationConfig = {
  images: DEFAULT_EPUB_IMAGES_CONFIG,
  delivery: DEFAULT_EPUB_DELIVERY_CONFIG,
};

/** A store's delivery fee: rate per MB, currency, the least fee a sale
 *  pays, and (amazon.co.jp) the size from which no fee is charged. */
export interface KdpDeliveryRate {
  marketplace: KdpMarketplace;
  /** ISO 4217 code. */
  currency: string;
  ratePerMb: number;
  minimumFee: number;
  /** Files of this many MB or more pay no delivery fee. */
  freeFromMb?: number;
}

/** KDP's delivery rates for the 70 % royalty option, per store (KDP Help,
 *  "Digital Book Pricing", as of December 2026). File sizes are rounded up
 *  to the kilobyte. */
export const KDP_DELIVERY_RATES: Readonly<Record<KdpMarketplace, KdpDeliveryRate>> = {
  com: { marketplace: 'com', currency: 'USD', ratePerMb: 0.15, minimumFee: 0.01 },
  ca: { marketplace: 'ca', currency: 'CAD', ratePerMb: 0.15, minimumFee: 0.01 },
  'com.br': { marketplace: 'com.br', currency: 'BRL', ratePerMb: 0.3, minimumFee: 0.01 },
  'com.mx': { marketplace: 'com.mx', currency: 'MXN', ratePerMb: 1, minimumFee: 0.01 },
  'co.uk': { marketplace: 'co.uk', currency: 'GBP', ratePerMb: 0.1, minimumFee: 0.01 },
  de: { marketplace: 'de', currency: 'EUR', ratePerMb: 0.12, minimumFee: 0.01 },
  fr: { marketplace: 'fr', currency: 'EUR', ratePerMb: 0.12, minimumFee: 0.01 },
  es: { marketplace: 'es', currency: 'EUR', ratePerMb: 0.12, minimumFee: 0.01 },
  it: { marketplace: 'it', currency: 'EUR', ratePerMb: 0.12, minimumFee: 0.01 },
  nl: { marketplace: 'nl', currency: 'EUR', ratePerMb: 0.12, minimumFee: 0.01 },
  in: { marketplace: 'in', currency: 'INR', ratePerMb: 7, minimumFee: 1 },
  'co.jp': { marketplace: 'co.jp', currency: 'JPY', ratePerMb: 1, minimumFee: 1, freeFromMb: 10 },
  'com.au': { marketplace: 'com.au', currency: 'AUD', ratePerMb: 0.15, minimumFee: 0.01 },
};

export const KDP_MARKETPLACES = Object.keys(KDP_DELIVERY_RATES) as KdpMarketplace[];

const clamp = (v: number, lo: number, hi: number): number => Math.min(hi, Math.max(lo, v));
const finite = (v: number | undefined): v is number => typeof v === 'number' && Number.isFinite(v);

export function resolveEpubImagesConfig(partial?: EpubImagesConfig): Required<EpubImagesConfig> {
  const d = DEFAULT_EPUB_IMAGES_CONFIG;
  return {
    optimize: partial?.optimize ?? d.optimize,
    maxLongSide: finite(partial?.maxLongSide) ? Math.max(0, Math.round(partial.maxLongSide)) : d.maxLongSide,
    quality: finite(partial?.quality) ? clamp(Math.round(partial.quality), 1, 100) : d.quality,
    convertWebp: partial?.convertWebp ?? d.convertWebp,
  };
}

export function resolveEpubDeliveryConfig(partial?: EpubDeliveryConfig): ResolvedEpubGenerationConfig['delivery'] {
  const d = DEFAULT_EPUB_DELIVERY_CONFIG;
  const marketplace = partial?.marketplace && partial.marketplace in KDP_DELIVERY_RATES ? partial.marketplace : d.marketplace;
  const prices = partial?.listPrices?.filter((p) => finite(p) && p > 0);
  return {
    report: partial?.report ?? d.report,
    marketplace,
    ...(finite(partial?.ratePerMb) && partial.ratePerMb >= 0 ? { ratePerMb: partial.ratePerMb } : {}),
    royaltyRate: finite(partial?.royaltyRate) ? clamp(partial.royaltyRate, 0, 1) : d.royaltyRate,
    vatRate: finite(partial?.vatRate) ? clamp(partial.vatRate, 0, 1) : d.vatRate,
    listPrices: prices && prices.length > 0 ? [...prices] : [...d.listPrices],
    warnAboveMb: finite(partial?.warnAboveMb) ? Math.max(0, partial.warnAboveMb) : d.warnAboveMb,
    heaviest: finite(partial?.heaviest) ? Math.max(1, Math.round(partial.heaviest)) : d.heaviest,
  };
}

export function resolveEpubGenerationConfig(partial?: EpubGenerationConfig): ResolvedEpubGenerationConfig {
  return {
    images: resolveEpubImagesConfig(partial?.images),
    delivery: resolveEpubDeliveryConfig(partial?.delivery),
  };
}

function stripEpubImagesDefaults(images?: EpubImagesConfig): EpubImagesConfig | undefined {
  if (!images) return undefined;
  const d = DEFAULT_EPUB_IMAGES_CONFIG;
  const out: EpubImagesConfig = {};
  if (images.optimize !== undefined && images.optimize !== d.optimize) out.optimize = images.optimize;
  if (images.maxLongSide !== undefined && images.maxLongSide !== d.maxLongSide) out.maxLongSide = images.maxLongSide;
  if (images.quality !== undefined && images.quality !== d.quality) out.quality = images.quality;
  if (images.convertWebp !== undefined && images.convertWebp !== d.convertWebp) out.convertWebp = images.convertWebp;
  return Object.keys(out).length > 0 ? out : undefined;
}

const samePrices = (a: readonly number[], b: readonly number[]): boolean =>
  a.length === b.length && a.every((v, i) => v === b[i]);

function stripEpubDeliveryDefaults(delivery?: EpubDeliveryConfig): EpubDeliveryConfig | undefined {
  if (!delivery) return undefined;
  const d = DEFAULT_EPUB_DELIVERY_CONFIG;
  const out: EpubDeliveryConfig = {};
  if (delivery.report !== undefined && delivery.report !== d.report) out.report = delivery.report;
  if (delivery.marketplace !== undefined && delivery.marketplace !== d.marketplace) out.marketplace = delivery.marketplace;
  if (delivery.ratePerMb !== undefined) out.ratePerMb = delivery.ratePerMb;
  if (delivery.royaltyRate !== undefined && delivery.royaltyRate !== d.royaltyRate) out.royaltyRate = delivery.royaltyRate;
  if (delivery.vatRate !== undefined && delivery.vatRate !== d.vatRate) out.vatRate = delivery.vatRate;
  if (delivery.listPrices !== undefined && !samePrices(delivery.listPrices, d.listPrices)) out.listPrices = [...delivery.listPrices];
  if (delivery.warnAboveMb !== undefined && delivery.warnAboveMb !== d.warnAboveMb) out.warnAboveMb = delivery.warnAboveMb;
  if (delivery.heaviest !== undefined && delivery.heaviest !== d.heaviest) out.heaviest = delivery.heaviest;
  return Object.keys(out).length > 0 ? out : undefined;
}

export function stripEpubGenerationDefaults(cfg?: EpubGenerationConfig): EpubGenerationConfig | undefined {
  if (!cfg) return undefined;
  const out: EpubGenerationConfig = {};
  const images = stripEpubImagesDefaults(cfg.images);
  if (images) out.images = images;
  const delivery = stripEpubDeliveryDefaults(cfg.delivery);
  if (delivery) out.delivery = delivery;
  return Object.keys(out).length > 0 ? out : undefined;
}

/** What one list price leaves the author once the store has taken its
 *  share, the VAT and the delivery fee. */
export interface EpubRoyaltyRow {
  listPrice: number;
  /** `royaltyRate × (price − VAT − fee)`, never below 0. */
  royalty: number;
  /** What the same sale would pay with no delivery fee. */
  royaltyWithoutFee: number;
}

/** The delivery fee of a file of `bytes` on a store, and the royalty it
 *  leaves at each list price. */
export interface EpubDeliveryEstimate {
  marketplace: KdpMarketplace;
  currency: string;
  ratePerMb: number;
  /** The file's size as the store counts it: rounded up to the kilobyte,
   *  in MB (1 MB = 1,024 KB). */
  megabytes: number;
  /** The fee each sale pays. */
  fee: number;
  rows: EpubRoyaltyRow[];
}

const cents = (v: number): number => Math.round(v * 100) / 100;

/** The delivery fee and royalties of an EPUB of `bytes` under the
 *  `delivery` settings (resolved or as stored). An estimate: the store
 *  counts the file it converts the EPUB to, close to the EPUB's own size
 *  for most books. */
export function estimateEpubDelivery(bytes: number, delivery?: EpubDeliveryConfig): EpubDeliveryEstimate {
  const d = resolveEpubDeliveryConfig(delivery);
  const rate = KDP_DELIVERY_RATES[d.marketplace];
  const ratePerMb = d.ratePerMb ?? rate.ratePerMb;
  const megabytes = Math.ceil(Math.max(0, bytes) / 1024) / 1024;
  const free = rate.freeFromMb !== undefined && megabytes >= rate.freeFromMb;
  const fee = free ? 0 : cents(Math.max(rate.minimumFee, megabytes * ratePerMb));
  const rows = d.listPrices.map((listPrice) => {
    const net = listPrice / (1 + d.vatRate);
    return {
      listPrice,
      royalty: cents(Math.max(0, d.royaltyRate * (net - fee))),
      royaltyWithoutFee: cents(Math.max(0, d.royaltyRate * net)),
    };
  });
  return { marketplace: d.marketplace, currency: rate.currency, ratePerMb, megabytes, fee, rows };
}
