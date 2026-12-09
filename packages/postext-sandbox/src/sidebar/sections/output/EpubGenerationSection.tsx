'use client';

// The EPUB settings (#1882): pictures made lighter for the EPUB, and the
// weight report with the delivery fee a Kindle store keeps per sale.

import { memo, useEffect, useState } from 'react';
import {
  DEFAULT_EPUB_DELIVERY_CONFIG,
  DEFAULT_EPUB_IMAGES_CONFIG,
  KDP_DELIVERY_RATES,
  resolveEpubGenerationConfig,
} from 'postext';
import type { EpubDeliveryConfig, EpubGenerationConfig, EpubImagesConfig, KdpMarketplace } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../context/SandboxContext.js';
import { CollapsibleSection, NestedGroup, NumberInput, SelectInput, TextInput, ToggleSwitch } from '../../../controls/index.js';

/** The stores, written out so the settings search finds their names. */
export const MARKETPLACE_OPTIONS: { value: KdpMarketplace; label: string }[] = [
  { value: 'com', label: 'amazon.com (USD)' },
  { value: 'ca', label: 'amazon.ca (CAD)' },
  { value: 'com.br', label: 'amazon.com.br (BRL)' },
  { value: 'com.mx', label: 'amazon.com.mx (MXN)' },
  { value: 'co.uk', label: 'amazon.co.uk (GBP)' },
  { value: 'de', label: 'amazon.de (EUR)' },
  { value: 'fr', label: 'amazon.fr (EUR)' },
  { value: 'es', label: 'amazon.es (EUR)' },
  { value: 'it', label: 'amazon.it (EUR)' },
  { value: 'nl', label: 'amazon.nl (EUR)' },
  { value: 'in', label: 'amazon.in (INR)' },
  { value: 'co.jp', label: 'amazon.co.jp (JPY)' },
  { value: 'com.au', label: 'amazon.com.au (AUD)' },
];

const DI = DEFAULT_EPUB_IMAGES_CONFIG;
const DD = DEFAULT_EPUB_DELIVERY_CONFIG;

/** `2.99, 4.99` as numbers; the positive ones, in order. */
export function parseListPrices(text: string): number[] {
  return text.split(/[,;\s]+/).map((p) => Number(p.replace(/[^\d.]/g, ''))).filter((p) => Number.isFinite(p) && p > 0);
}

/** A part of `epubGeneration` with `field` set, or removed when `value`
 *  is undefined; undefined when nothing is left. */
function withField<T extends object, K extends keyof T>(part: T | undefined, field: K, value: T[K] | undefined): T | undefined {
  const next = { ...part } as T;
  if (value === undefined) delete next[field];
  else next[field] = value;
  return Object.keys(next).length > 0 ? next : undefined;
}

export const EpubGenerationSection = memo(function EpubGenerationSection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const raw = useSandboxSelector((s) => s.config.epubGeneration);
  const cfg = resolveEpubGenerationConfig(raw);
  const store = KDP_DELIVERY_RATES[cfg.delivery.marketplace];

  const write = (next: EpubGenerationConfig) => {
    const value = Object.keys(next).length > 0 ? next : undefined;
    dispatch({ type: 'UPDATE_CONFIG', payload: { epubGeneration: value } });
  };
  const setImages = <K extends keyof EpubImagesConfig>(field: K, value: EpubImagesConfig[K] | undefined) => {
    const images = withField(raw?.images, field, value);
    const rest: EpubGenerationConfig = { ...raw };
    delete rest.images;
    write(images ? { ...rest, images } : rest);
  };
  const setDelivery = <K extends keyof EpubDeliveryConfig>(field: K, value: EpubDeliveryConfig[K] | undefined) => {
    const delivery = withField(raw?.delivery, field, value);
    const rest: EpubGenerationConfig = { ...raw };
    delete rest.delivery;
    write(delivery ? { ...rest, delivery } : rest);
  };

  // The prices are typed as text and kept while they are being written.
  const pricesText = cfg.delivery.listPrices.join(', ');
  const [prices, setPrices] = useState(pricesText);
  useEffect(() => setPrices(pricesText), [pricesText]);

  const hasOverrides = raw !== undefined && Object.keys(raw).length > 0;
  const rawPrices = raw?.delivery?.listPrices;

  return (
    <CollapsibleSection
      title={labels.epubGenerationSection}
      sectionId="epubGeneration"
      onReset={() => write({})}
      hasOverrides={hasOverrides}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.resetSectionConfirm}
    >
      <ToggleSwitch
        label={labels.epubOptimizeImages}
        checked={cfg.images.optimize}
        onChange={(v) => setImages('optimize', v)}
        tooltip={labels.epubOptimizeImagesTooltip}
        isDefault={raw?.images?.optimize === undefined || cfg.images.optimize === DI.optimize}
        onReset={() => setImages('optimize', undefined)}
      />
      {cfg.images.optimize && (
        <NestedGroup>
          <NumberInput
            label={labels.epubMaxImageSide}
            value={cfg.images.maxLongSide}
            onChange={(v) => setImages('maxLongSide', v)}
            min={0}
            max={8192}
            step={64}
            suffix="px"
            widthCh={6}
            tooltip={labels.epubMaxImageSideTooltip}
            isDefault={cfg.images.maxLongSide === DI.maxLongSide}
            onReset={() => setImages('maxLongSide', undefined)}
          />
          <NumberInput
            label={labels.epubImageQuality}
            value={cfg.images.quality}
            onChange={(v) => setImages('quality', v)}
            min={1}
            max={100}
            tooltip={labels.epubImageQualityTooltip}
            isDefault={cfg.images.quality === DI.quality}
            onReset={() => setImages('quality', undefined)}
          />
        </NestedGroup>
      )}
      <ToggleSwitch
        label={labels.epubConvertWebp}
        checked={cfg.images.convertWebp}
        onChange={(v) => setImages('convertWebp', v)}
        tooltip={labels.epubConvertWebpTooltip}
        isDefault={cfg.images.convertWebp === DI.convertWebp}
        onReset={() => setImages('convertWebp', undefined)}
      />

      <ToggleSwitch
        label={labels.epubDeliveryReport}
        checked={cfg.delivery.report}
        onChange={(v) => setDelivery('report', v)}
        tooltip={labels.epubDeliveryReportTooltip}
        isDefault={cfg.delivery.report === DD.report}
        onReset={() => setDelivery('report', undefined)}
      />
      {cfg.delivery.report && (
        <NestedGroup>
          <SelectInput
            label={labels.epubMarketplace}
            value={cfg.delivery.marketplace}
            options={MARKETPLACE_OPTIONS}
            onChange={(v) => setDelivery('marketplace', v as KdpMarketplace)}
            tooltip={labels.epubMarketplaceTooltip}
            isDefault={cfg.delivery.marketplace === DD.marketplace}
            onReset={() => setDelivery('marketplace', undefined)}
          />
          <NumberInput
            label={labels.epubRatePerMb}
            value={cfg.delivery.ratePerMb ?? store.ratePerMb}
            onChange={(v) => setDelivery('ratePerMb', v)}
            min={0}
            max={100}
            step={0.01}
            suffix={store.currency}
            widthCh={6}
            tooltip={labels.epubRatePerMbTooltip}
            isDefault={cfg.delivery.ratePerMb === undefined}
            onReset={() => setDelivery('ratePerMb', undefined)}
          />
          <NumberInput
            label={labels.epubRoyaltyRate}
            value={Math.round(cfg.delivery.royaltyRate * 100)}
            onChange={(v) => setDelivery('royaltyRate', v / 100)}
            min={0}
            max={100}
            suffix="%"
            tooltip={labels.epubRoyaltyRateTooltip}
            isDefault={cfg.delivery.royaltyRate === DD.royaltyRate}
            onReset={() => setDelivery('royaltyRate', undefined)}
          />
          <NumberInput
            label={labels.epubVatRate}
            value={Math.round(cfg.delivery.vatRate * 1000) / 10}
            onChange={(v) => setDelivery('vatRate', v / 100)}
            min={0}
            max={50}
            step={0.5}
            suffix="%"
            tooltip={labels.epubVatRateTooltip}
            isDefault={cfg.delivery.vatRate === DD.vatRate}
            onReset={() => setDelivery('vatRate', undefined)}
          />
          <TextInput
            label={labels.epubListPrices}
            value={prices}
            onChange={setPrices}
            onBlur={() => {
              const parsed = parseListPrices(prices);
              if (parsed.length === 0) setPrices(pricesText);
              else if (parsed.join(',') !== cfg.delivery.listPrices.join(',')) setDelivery('listPrices', parsed);
            }}
            placeholder={DD.listPrices.join(', ')}
            tooltip={labels.epubListPricesTooltip}
            isDefault={rawPrices === undefined}
            onReset={() => setDelivery('listPrices', undefined)}
          />
          <NumberInput
            label={labels.epubWarnAboveMb}
            value={cfg.delivery.warnAboveMb}
            onChange={(v) => setDelivery('warnAboveMb', v)}
            min={0}
            max={650}
            step={0.5}
            suffix="MB"
            tooltip={labels.epubWarnAboveMbTooltip}
            isDefault={cfg.delivery.warnAboveMb === DD.warnAboveMb}
            onReset={() => setDelivery('warnAboveMb', undefined)}
          />
          <NumberInput
            label={labels.epubHeaviest}
            value={cfg.delivery.heaviest}
            onChange={(v) => setDelivery('heaviest', v)}
            min={1}
            max={50}
            tooltip={labels.epubHeaviestTooltip}
            isDefault={cfg.delivery.heaviest === DD.heaviest}
            onReset={() => setDelivery('heaviest', undefined)}
          />
        </NestedGroup>
      )}
    </CollapsibleSection>
  );
});
