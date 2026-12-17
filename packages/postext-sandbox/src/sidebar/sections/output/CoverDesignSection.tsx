'use client';

/**
 * The design's `cover` part (#1667, #1669): what every version of the book
 * and every book of a collection shares on its cover — the sheet's ground
 * and picture, a ground per zone, where each zone's text sits, the
 * barcode's size and the mirrored bleed. The versions, the texts and the
 * printer's files are the book's, in the Cover panel.
 *
 * A case, a jacket or an endpaper may have a design of its own
 * (`cover.sheets`, #1673): with the Cover panel showing such a sheet, the
 * group edits that sheet's design when it has one, and says so.
 */

import { memo } from 'react';
import { BookMarked } from '../../../icons/index.js';
import type { ColorValue } from 'postext';
import type { CoverBarcodePlacement, CoverConfig, CoverSheetKind, CoverSheetName, CoverZoneName } from 'postext/production';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../context/SandboxContext.js';
import { CollapsibleSection, ColorPicker, NumberInput, SelectInput, ToggleSwitch } from '../../../controls/index.js';
import { Button } from '../../../ui/index.js';
import type { SandboxLabels } from '../../../types/labels.js';
import { useCoverChoice } from '../../../cover/coverStore.js';
import { useEditedDesign } from '../../../cover/useEditedDesign.js';
import { SheetDesignChoice } from '../../../cover/panel/SheetDesignChoice.js';

const ZONES: readonly [CoverZoneName, keyof SandboxLabels][] = [
  ['front', 'coverZoneFront'],
  ['spine', 'coverZoneSpine'],
  ['back', 'coverZoneBack'],
  ['flapFront', 'coverZoneFlapFront'],
  ['flapBack', 'coverZoneFlapBack'],
];
/** An endpaper's panels: what an endpaper's own design grounds. */
const ENDPAPER_ZONES: readonly [CoverZoneName, keyof SandboxLabels][] = [
  ['pastedown', 'coverZonePastedown'],
  ['flyleaf', 'coverZoneFlyleaf'],
];
const ENDPAPER_NAMES: ReadonlySet<CoverSheetName> = new Set(['endpapers', 'endpaperFront', 'endpaperBack']);
/** The sheet the Cover panel shows, by name (a case's is `cover`). */
const SHEET_LABEL: Record<CoverSheetKind, keyof SandboxLabels> = {
  cover: 'coverSheetCase',
  jacket: 'coverSheetJacket',
  endpaperFront: 'coverSheetEndpaperFront',
  endpaperBack: 'coverSheetEndpaperBack',
};

/** The zones the barcode may stand in (a flap the sheet lacks stands by
 *  its board), and the nine points of a zone's safe area. */
const BARCODE_ZONES: readonly [CoverZoneName, keyof SandboxLabels][] = [
  ['back', 'coverZoneBack'],
  ['front', 'coverZoneFront'],
  ['spine', 'coverZoneSpine'],
  ['flapBack', 'coverZoneFlapBack'],
  ['flapFront', 'coverZoneFlapFront'],
];
type BarcodeEdge = NonNullable<CoverBarcodePlacement['edge']>;
const BARCODE_EDGES: readonly [BarcodeEdge, keyof SandboxLabels][] = [
  ['top-left', 'headerFooterFrameEdgeTopLeft'],
  ['top', 'headerFooterFrameEdgeTop'],
  ['top-right', 'headerFooterFrameEdgeTopRight'],
  ['left', 'headerFooterFrameEdgeLeft'],
  ['center', 'headerFooterFrameEdgeCenter'],
  ['right', 'headerFooterFrameEdgeRight'],
  ['bottom-left', 'headerFooterFrameEdgeBottomLeft'],
  ['bottom', 'headerFooterFrameEdgeBottom'],
  ['bottom-right', 'headerFooterFrameEdgeBottomRight'],
];

const WHITE: ColorValue = { hex: '#ffffff', model: 'hex' };

/** A cover design without its empty fields; undefined when nothing is left. */
function prune(c: CoverConfig): CoverConfig | undefined {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(c)) {
    if (v === undefined) continue;
    if (v && typeof v === 'object' && !Array.isArray(v) && Object.keys(v).length === 0) continue;
    out[k] = v;
  }
  return Object.keys(out).length > 0 ? (out as CoverConfig) : undefined;
}

export const CoverDesignSection = memo(function CoverDesignSection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const raw = useSandboxSelector((s) => s.config.cover);
  const resources = useSandboxSelector((s) => s.resources);
  const sheetKind = useCoverChoice().sheet;
  const { design: cover, target, write } = useEditedDesign();
  const commit = (next: CoverConfig) => write(prune(next));
  const zones = target && ENDPAPER_NAMES.has(target) ? ENDPAPER_ZONES : ZONES;
  const setZone = (zone: CoverZoneName, color: ColorValue | undefined) => {
    const zones: Partial<Record<CoverZoneName, ColorValue>> = { ...cover.zones };
    if (color === undefined) delete zones[zone];
    else zones[zone] = color;
    commit({ ...cover, zones });
  };
  const setAlign = (zone: CoverZoneName, align: 'top' | 'middle' | 'bottom' | undefined) => {
    const verticalAlign: Partial<Record<CoverZoneName, 'top' | 'middle' | 'bottom'>> = { ...cover.verticalAlign };
    if (align === undefined) delete verticalAlign[zone];
    else verticalAlign[zone] = align;
    commit({ ...cover, verticalAlign });
  };
  /** One field of the barcode's place; the default drops it, and an
   *  empty place drops `barcode`. */
  const setBarcode = <K extends keyof CoverBarcodePlacement>(key: K, value: CoverBarcodePlacement[K] | undefined) => {
    const barcode: CoverBarcodePlacement = { ...cover.barcode };
    if (value === undefined) delete barcode[key];
    else barcode[key] = value;
    commit({ ...cover, barcode });
  };
  const pictures = resources.filter((r) => r.kind === 'bitmap' || r.kind === 'svg');
  const zoneName = (key: keyof SandboxLabels) => String(labels[key]);

  return (
    <CollapsibleSection
      title={labels.coverDesignSection}
      sectionId="cover"
      defaultOpen
      hasOverrides={raw !== undefined}
      onReset={() => dispatch({ type: 'UPDATE_CONFIG', payload: { cover: undefined } })}
    >
      <p className="px-3 py-1 text-xs text-(--slate)">{labels.coverDesignIntro}</p>
      <div className="px-3 py-1.5">
        <Button variant="outline" size="sm" icon={<BookMarked size={13} />} onClick={() => dispatch({ type: 'SET_PANEL', payload: 'cover' })}>
          {labels.coverDesignOpenPanel}
        </Button>
      </div>
      {sheetKind !== 'cover' || target ? (
        <p className="px-3 py-1 text-xs text-(--slate)">{labels.coverDesignShownSheet.replace('__sheet__', String(labels[SHEET_LABEL[sheetKind]]))}</p>
      ) : null}
      <SheetDesignChoice />
      <ColorPicker
        label={labels.coverDesignBackground}
        value={cover.background ?? WHITE}
        onChange={(background) => commit({ ...cover, background })}
        isDefault={cover.background === undefined}
        onReset={() => commit({ ...cover, background: undefined })}
        fieldId="cover-background"
      />
      <SelectInput
        label={labels.coverDesignImage}
        value={cover.image?.resourceId ?? ''}
        options={[{ value: '', label: labels.coverDesignImageNone }, ...pictures.map((r) => ({ value: r.id, label: r.id }))]}
        onChange={(id) => commit({ ...cover, image: id ? { ...cover.image, resourceId: id } : undefined })}
        isDefault={cover.image === undefined}
      />
      {cover.image && (
        <SelectInput
          label={labels.coverDesignImageArea}
          value={cover.image.area ?? 'sheet'}
          variant="segmented"
          options={[{ value: 'sheet', label: labels.coverDesignImageSheet }, { value: 'front', label: labels.coverDesignImageFront }]}
          onChange={(area) => commit({ ...cover, image: { ...cover.image!, area: area === 'front' ? 'front' : 'sheet' } })}
          isDefault={cover.image.area === undefined}
        />
      )}
      {zones.map(([zone, key]) => (
        <ColorPicker
          key={zone}
          label={labels.coverDesignZoneGround.replace('__zone__', zoneName(key))}
          value={cover.zones?.[zone] ?? cover.background ?? WHITE}
          onChange={(c) => setZone(zone, c)}
          isDefault={cover.zones?.[zone] === undefined}
          onReset={() => setZone(zone, undefined)}
          fieldId={`cover-zone-${zone}`}
        />
      ))}
      {zones.filter(([zone]) => zone !== 'spine').map(([zone, key]) => (
        <SelectInput
          key={zone}
          label={labels.coverDesignAlign.replace('__zone__', zoneName(key))}
          value={cover.verticalAlign?.[zone] ?? 'top'}
          variant="segmented"
          options={[
            { value: 'top', label: labels.coverDesignAlignTop },
            { value: 'middle', label: labels.coverDesignAlignMiddle },
            { value: 'bottom', label: labels.coverDesignAlignBottom },
          ]}
          onChange={(v) => setAlign(zone, v === 'top' ? undefined : (v as 'middle' | 'bottom'))}
          isDefault={cover.verticalAlign?.[zone] === undefined}
          onReset={() => setAlign(zone, undefined)}
        />
      ))}
      <NumberInput
        label={labels.coverDesignBarcodeSize}
        tooltip={labels.coverDesignBarcodeSizeTooltip}
        value={Math.round((cover.barcodeMagnification ?? 1) * 100)}
        min={80}
        max={200}
        step={5}
        suffix="%"
        onChange={(v) => commit({ ...cover, barcodeMagnification: v === 100 ? undefined : v / 100 })}
        isDefault={cover.barcodeMagnification === undefined}
        onReset={() => commit({ ...cover, barcodeMagnification: undefined })}
      />
      {target && ENDPAPER_NAMES.has(target) ? null : (
        <>
          <SelectInput
            label={labels.coverDesignBarcodeZone}
            tooltip={labels.coverDesignBarcodeZoneTooltip}
            value={cover.barcode?.zone ?? 'back'}
            options={BARCODE_ZONES.map(([zone, key]) => ({ value: zone, label: zoneName(key) }))}
            onChange={(zone) => setBarcode('zone', zone === 'back' ? undefined : (zone as CoverZoneName))}
            isDefault={cover.barcode?.zone === undefined}
            onReset={() => setBarcode('zone', undefined)}
          />
          <SelectInput
            label={labels.coverDesignBarcodeEdge}
            tooltip={labels.coverDesignBarcodeEdgeTooltip}
            value={cover.barcode?.edge ?? 'bottom-right'}
            options={BARCODE_EDGES.map(([edge, key]) => ({ value: edge, label: String(labels[key]) }))}
            onChange={(edge) => setBarcode('edge', edge === 'bottom-right' ? undefined : (edge as BarcodeEdge))}
            isDefault={cover.barcode?.edge === undefined}
            onReset={() => setBarcode('edge', undefined)}
          />
          {(['x', 'y'] as const).map((axis) => (
            <NumberInput
              key={axis}
              label={axis === 'x' ? labels.coverDesignBarcodeX : labels.coverDesignBarcodeY}
              tooltip={labels.coverDesignBarcodeOffsetTooltip}
              value={cover.barcode?.[axis] ?? 0}
              min={-300}
              max={300}
              step={0.5}
              suffix="mm"
              onChange={(v) => setBarcode(axis, v === 0 ? undefined : v)}
              isDefault={cover.barcode?.[axis] === undefined}
              onReset={() => setBarcode(axis, undefined)}
            />
          ))}
        </>
      )}
      <ToggleSwitch
        label={labels.coverDesignMirror}
        tooltip={labels.coverDesignMirrorTooltip}
        checked={cover.mirrorMargin !== undefined}
        onChange={(on) => commit({ ...cover, mirrorMargin: on ? 3 : undefined })}
        isDefault={cover.mirrorMargin === undefined}
      />
      {cover.mirrorMargin !== undefined && (
        <NumberInput
          label={labels.coverDesignMirrorMargin}
          value={cover.mirrorMargin}
          min={2}
          max={20}
          step={0.5}
          suffix="mm"
          onChange={(mirrorMargin) => commit({ ...cover, mirrorMargin })}
        />
      )}
    </CollapsibleSection>
  );
});
