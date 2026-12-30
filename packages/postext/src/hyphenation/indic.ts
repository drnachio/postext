import type { HyphenationLocale } from '../types.js';

export type IndicLocale = Extract<HyphenationLocale, 'hi' | 'mr' | 'bn' | 'as' | 'pa' | 'gu' | 'or' | 'ta' | 'te' | 'kn' | 'ml'>;

/** The script each Indic dictionary reads (ISO 15924): Punjabi in
 *  Shahmukhi (`pa-Arab`) has no patterns. */
export const INDIC_SCRIPTS: Readonly<Record<IndicLocale, string>> = {
  hi: 'Deva', mr: 'Deva', bn: 'Beng', as: 'Beng', pa: 'Guru', gu: 'Gujr', or: 'Orya', ta: 'Taml', te: 'Telu', kn: 'Knda', ml: 'Mlym',
};
