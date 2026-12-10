import { siteLocale, type SiteLocale } from "@/i18n/locales";
import type { DocsLearningCopy, LocaleProfilesBundle, ProfilesSectionCopy } from "./profilesCopy/types";
import { AR_BUNDLE } from "./profilesCopy/ar";
import { CA_BUNDLE } from "./profilesCopy/ca";
import { DE_BUNDLE } from "./profilesCopy/de";
import { EL_BUNDLE } from "./profilesCopy/el";
import { EN_BUNDLE } from "./profilesCopy/en";
import { ES_BUNDLE } from "./profilesCopy/es";
import { FR_BUNDLE } from "./profilesCopy/fr";
import { IT_BUNDLE } from "./profilesCopy/it";
import { JA_BUNDLE } from "./profilesCopy/ja";
import { PT_BUNDLE } from "./profilesCopy/pt";
import { RU_BUNDLE } from "./profilesCopy/ru";
import { ZH_BUNDLE } from "./profilesCopy/zh";

export type { DocsLearningCopy, LearningPathCopy, LocaleProfilesBundle, ProfileCardCopy, ProfilesSectionCopy } from "./profilesCopy/types";

const BUNDLES: Record<SiteLocale, LocaleProfilesBundle> = {
  ar: AR_BUNDLE,
  ca: CA_BUNDLE,
  de: DE_BUNDLE,
  el: EL_BUNDLE,
  en: EN_BUNDLE,
  es: ES_BUNDLE,
  fr: FR_BUNDLE,
  it: IT_BUNDLE,
  ja: JA_BUNDLE,
  pt: PT_BUNDLE,
  ru: RU_BUNDLE,
  zh: ZH_BUNDLE,
};

export function getProfilesCopy(locale: string): ProfilesSectionCopy {
  return BUNDLES[siteLocale(locale)].profiles;
}

export function getDocsLearningCopy(locale: string): DocsLearningCopy {
  return BUNDLES[siteLocale(locale)].learning;
}
