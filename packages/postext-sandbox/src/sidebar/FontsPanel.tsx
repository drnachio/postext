'use client';

import { BookFonts } from './BookFonts.js';
import { VariationFamilies } from './VariationFamilies.js';
import { useCallback, useRef, useState } from 'react';
import { ChevronRight, Pencil, Plus, RotateCcw, Trash2, Type, Upload } from '../icons/index.js';
import type { CustomFontFamily, CustomFontVariant, CustomFontStyle } from 'postext';
import {
  useSandboxDispatch,
  useSandboxLabels,
  useSandboxSelector,
} from '../context/SandboxContext.js';
import { Button, ConfirmPopover, EmptyState, IconButton, PanelBody, PanelHeader, cn } from '../ui/index.js';
import { ToggleSwitch } from '../controls/index.js';
import type { SandboxLabels } from '../types/index.js';
import {
  deleteFontFile,
  formatFromFilename,
  generateFontFileId,
  putFontFile,
} from '../storage/fontStorage.js';

function newFamilyName(existing: CustomFontFamily[], base: string): string {
  if (!existing.some((f) => f.name === base)) return base;
  let i = 2;
  while (existing.some((f) => f.name === `${base} ${i}`)) i++;
  return `${base} ${i}`;
}

/** `families` with the family `current` named `next` (trimmed). Null when
 *  there is nothing to rename: an empty name, the name it has, or the name
 *  of another family. */
export function familiesRenamed(families: readonly CustomFontFamily[], current: string, next: string): CustomFontFamily[] | null {
  const trimmed = next.trim();
  if (!trimmed || trimmed === current) return null;
  if (families.some((f) => f.name === trimmed)) return null;
  return families.map((f) => (f.name === current ? { ...f, name: trimmed } : f));
}

/** `families` with `partial` laid over the face at `index` of the family
 *  `familyName` (its weight, its style). */
export function familiesWithFace(families: readonly CustomFontFamily[], familyName: string, index: number, partial: Partial<CustomFontVariant>): CustomFontFamily[] {
  return families.map((f) => (f.name === familyName
    ? { ...f, variants: f.variants.map((v, i) => (i === index ? { ...v, ...partial } : v)) }
    : f));
}

/** `families` without the face at `index` of the family `familyName`. The
 *  face's file is the caller's to delete. */
export function familiesWithoutFace(families: readonly CustomFontFamily[], familyName: string, index: number): CustomFontFamily[] {
  return families.map((f) => (f.name === familyName ? { ...f, variants: f.variants.filter((_, i) => i !== index) } : f));
}

const WEIGHTS: number[] = [100, 200, 300, 400, 500, 600, 700, 800, 900];

const COMPACT_CONTROL: React.CSSProperties = {
  borderColor: 'var(--rule)',
  backgroundColor: 'var(--surface)',
  color: 'var(--foreground)',
  padding: '2px 4px',
  borderRadius: 4,
  borderWidth: 1,
  borderStyle: 'solid',
  fontSize: 11,
};

export function FontsPanel() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const customFonts: CustomFontFamily[] = useSandboxSelector(
    (s) => s.config.customFonts ?? [],
  );

  const [editingName, setEditingName] = useState<string | null>(null);
  const [draftName, setDraftName] = useState('');
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});

  const toggleExpanded = (name: string) => {
    setExpanded((prev) => ({ ...prev, [name]: !prev[name] }));
  };

  const writeFamilies = useCallback(
    (next: CustomFontFamily[]) => {
      dispatch({
        type: 'UPDATE_CONFIG',
        payload: { customFonts: next.length > 0 ? next : undefined },
      });
    },
    [dispatch],
  );

  const updateFamily = useCallback(
    (name: string, partial: Partial<CustomFontFamily>) => {
      const next = customFonts.map((f) => (f.name === name ? { ...f, ...partial } : f));
      writeFamilies(next);
    },
    [customFonts, writeFamilies],
  );

  const addFamily = () => {
    const name = newFamilyName(customFonts, labels.customFontsNewFamilyName);
    writeFamilies([...customFonts, { name, variants: [] }]);
    setDraftName(name);
    setEditingName(name);
    setExpanded((prev) => ({ ...prev, [name]: true }));
  };

  const deleteFamily = async (name: string) => {
    const fam = customFonts.find((f) => f.name === name);
    if (fam) {
      await Promise.all(
        fam.variants.map((v) => deleteFontFile(v.fileId).catch(() => undefined)),
      );
    }
    writeFamilies(customFonts.filter((f) => f.name !== name));
  };

  const commitRename = (currentName: string) => {
    const trimmed = draftName.trim();
    setEditingName(null);
    const next = familiesRenamed(customFonts, currentName, draftName);
    if (!next) return;
    writeFamilies(next);
    setExpanded((prev) => {
      if (!(currentName in prev)) return prev;
      const { [currentName]: wasOpen, ...rest } = prev;
      return { ...rest, [trimmed]: wasOpen };
    });
  };

  const addVariantFiles = async (
    familyName: string,
    files: File[],
    weight: number,
    style: CustomFontStyle,
  ) => {
    const prepared: CustomFontVariant[] = [];
    const rejectedNames: string[] = [];
    for (const file of files) {
      const format = formatFromFilename(file.name);
      if (!format) {
        rejectedNames.push(file.name);
        continue;
      }
      const fileId = generateFontFileId();
      const buffer = await file.arrayBuffer();
      await putFontFile({ fileId, fileName: file.name, format, buffer });
      prepared.push({ weight, style, fileId, format, fileName: file.name });
    }
    if (rejectedNames.length > 0) {
      setErrors((e) => ({
        ...e,
        [familyName]: `${labels.customFontsVariantUnsupported} (${rejectedNames.join(', ')})`,
      }));
    } else {
      setErrors((e) => {
        if (!(familyName in e)) return e;
        const rest = { ...e };
        delete rest[familyName];
        return rest;
      });
    }
    if (prepared.length === 0) return;
    const fam = customFonts.find((f) => f.name === familyName);
    if (!fam) return;
    // Always append — duplicate (weight, style) is allowed; the warnings
    // panel surfaces conflicts so the user can resolve them in the variant
    // settings above.
    updateFamily(familyName, { variants: [...fam.variants, ...prepared] });
  };

  const updateVariant = (
    familyName: string,
    index: number,
    partial: Partial<CustomFontVariant>,
  ) => {
    if (!customFonts.some((f) => f.name === familyName)) return;
    writeFamilies(familiesWithFace(customFonts, familyName, index, partial));
  };

  const removeVariant = async (familyName: string, index: number) => {
    const fam = customFonts.find((f) => f.name === familyName);
    if (!fam) return;
    const target = fam.variants[index];
    if (target) {
      await deleteFontFile(target.fileId).catch(() => undefined);
    }
    writeFamilies(familiesWithoutFace(customFonts, familyName, index));
  };

  const hasCustomFonts = customFonts.length > 0;

  const resetAll = async () => {
    await Promise.all(
      customFonts.flatMap((f) =>
        f.variants.map((v) => deleteFontFile(v.fileId).catch(() => undefined)),
      ),
    );
    writeFamilies([]);
  };

  return (
    <div className="flex h-full flex-col">
      <PanelHeader
        title={labels.navFonts}
        actions={
          hasCustomFonts && (
            <ConfirmPopover message={labels.resetSectionConfirm} onConfirm={() => { void resetAll(); }}>
              {({ open }) => <IconButton label={labels.reset} icon={<RotateCcw size={14} />} onClick={open} />}
            </ConfirmPopover>
          )
        }
      />
      <PanelBody padded>
        <BookFonts />
        <VariationFamilies />
        <h3 className="mb-1 text-[0.72rem] font-semibold tracking-[0.12em] text-(--slate) pt-caps">
          {labels.customFonts}
        </h3>
        <p className="mb-3 text-[0.68rem] leading-[1.4] text-(--slate)">
          {labels.customFontsTooltip}
        </p>
        {customFonts.length === 0 && (
          <EmptyState
            icon={<Type size={28} />}
            title={labels.customFontsNone}
            action={
              <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={addFamily}>
                {labels.customFontsAddFamily}
              </Button>
            }
          />
        )}
        {customFonts.map((family) => {
          const isEditing = editingName === family.name;
          const isOpen = expanded[family.name] ?? false;
          return (
            <div
              key={family.name}
              className="mb-3 rounded border"
              style={{ borderColor: 'var(--rule)' }}
            >
              <div
                className="flex items-center gap-1 px-2 py-1.5"
                style={{
                  borderColor: 'var(--rule)',
                  borderBottomWidth: isOpen ? 1 : 0,
                  borderBottomStyle: 'solid',
                }}
              >
                <IconButton
                  label={isOpen ? labels.customFontsCollapseFamily : labels.customFontsExpandFamily}
                  icon={<ChevronRight size={13} className={cn('transition-transform rtl:-scale-x-100', isOpen && 'rotate-90 rtl:-rotate-90')} />}
                  aria-expanded={isOpen}
                  onClick={() => toggleExpanded(family.name)}
                  tooltip={false}
                />
                {isEditing ? (
                  <input
                    dir="auto"
                    type="text"
                    autoFocus
                    value={draftName}
                    onChange={(e) => setDraftName(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        e.preventDefault();
                        commitRename(family.name);
                      } else if (e.key === 'Escape') {
                        e.preventDefault();
                        setEditingName(null);
                      }
                    }}
                    onBlur={() => commitRename(family.name)}
                    placeholder={labels.customFontsFamilyNamePlaceholder}
                    aria-label={labels.customFontsFamilyName}
                    className="min-w-0 flex-1 rounded border bg-transparent px-1.5 py-1 text-xs"
                    style={{ borderColor: 'var(--rule)', color: 'var(--foreground)' }}
                  />
                ) : (
                  <>
                    <IconButton
                      label={labels.customFontsEditFamilyName}
                      icon={<Pencil size={11} />}
                      onClick={() => {
                        setDraftName(family.name);
                        setEditingName(family.name);
                      }}
                    />
                    <span
                      className="min-w-0 flex-1 truncate text-xs font-medium"
                      style={{
                        color: 'var(--foreground)',
                        fontFamily: `"${family.name}", sans-serif`,
                      }}
                      title={family.name}
                    >
                      {family.name}
                    </span>
                  </>
                )}
                <ConfirmPopover
                  message={labels.customFontsDeleteFamilyConfirm}
                  onConfirm={() => {
                    void deleteFamily(family.name);
                  }}
                >
                  {({ open }) => (
                    <IconButton label={labels.customFontsDeleteFamily} icon={<Trash2 size={13} />} destructive onClick={open} />
                  )}
                </ConfirmPopover>
              </div>

              {isOpen && (
              <div className="px-2 py-2">
                <label className="mb-2 block text-xs text-(--slate)">
                  <span className="mb-0.5 block">{labels.customFontsFallback}</span>
                  <input
                    dir="auto"
                    type="text"
                    value={family.fallback ?? ''}
                    onChange={(e) => {
                      const value = e.target.value;
                      updateFamily(family.name, { fallback: value.trim() === '' ? undefined : value });
                    }}
                    placeholder={labels.customFontsFallbackPlaceholder}
                    aria-describedby={`font-fallback-help-${family.name}`}
                    className="w-full rounded border bg-transparent px-1.5 py-1 text-xs"
                    style={{ borderColor: 'var(--rule)', color: 'var(--foreground)' }}
                  />
                  <span id={`font-fallback-help-${family.name}`} className="mt-0.5 block">{labels.customFontsFallbackHelp}</span>
                </label>
                <ToggleSwitch
                  label={labels.customFontsRedistributable}
                  checked={family.redistributable !== false}
                  onChange={(v) => updateFamily(family.name, { redistributable: v ? undefined : false })}
                  tooltip={labels.customFontsRedistributableTooltip}
                  isDefault={family.redistributable === undefined}
                  onReset={() => updateFamily(family.name, { redistributable: undefined })}
                />
                {family.variants.map((variant, index) => (
                  <VariantRow
                    key={`${variant.fileId}-${index}`}
                    labels={labels}
                    variant={variant}
                    onWeightChange={(w) => updateVariant(family.name, index, { weight: w })}
                    onStyleChange={(s) => updateVariant(family.name, index, { style: s })}
                    onDelete={() => {
                      void removeVariant(family.name, index);
                    }}
                  />
                ))}

                <UploadVariantButton
                  labels={labels}
                  onPick={(files, weight, style) => {
                    void addVariantFiles(family.name, files, weight, style);
                  }}
                />
                {errors[family.name] && (
                  <p className="mt-1 text-xs" style={{ color: 'var(--destructive)' }}>
                    {errors[family.name]}
                  </p>
                )}
              </div>
              )}
            </div>
          );
        })}
        {customFonts.length > 0 && (
          <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={addFamily} className="mt-1">
            {labels.customFontsAddFamily}
          </Button>
        )}
      </PanelBody>
    </div>
  );
}

function VariantRow({
  labels,
  variant,
  onWeightChange,
  onStyleChange,
  onDelete,
}: {
  labels: SandboxLabels;
  variant: CustomFontVariant;
  onWeightChange: (w: number) => void;
  onStyleChange: (s: CustomFontStyle) => void;
  onDelete: () => void;
}) {
  return (
    <div className="mb-1.5 flex items-center gap-1">
      <select
        aria-label={labels.customFontsVariantWeight}
        value={String(variant.weight)}
        onChange={(e) => onWeightChange(Number(e.target.value))}
        style={COMPACT_CONTROL}
      >
        {WEIGHTS.map((w) => (
          <option key={w} value={String(w)}>
            {w}
          </option>
        ))}
      </select>
      <select
        aria-label={labels.customFontsVariantStyle}
        value={variant.style}
        onChange={(e) => onStyleChange(e.target.value as CustomFontStyle)}
        style={COMPACT_CONTROL}
      >
        <option value="normal">{labels.customFontsVariantStyleNormal}</option>
        <option value="italic">{labels.customFontsVariantStyleItalic}</option>
      </select>
      <span
        className="min-w-0 flex-1 truncate"
        style={{ color: 'var(--slate)', fontSize: 12, lineHeight: '16px' }}
        title={variant.fileName ?? `.${variant.format}`}
      >
        {variant.fileName ?? `.${variant.format}`}
      </span>
      <IconButton label={labels.customFontsVariantDelete} icon={<Trash2 size={13} />} destructive onClick={onDelete} />
    </div>
  );
}

function UploadVariantButton({
  labels,
  onPick,
}: {
  labels: SandboxLabels;
  onPick: (files: File[], weight: number, style: CustomFontStyle) => void;
}) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [pendingWeight, setPendingWeight] = useState<number>(400);
  const [pendingStyle, setPendingStyle] = useState<CustomFontStyle>('normal');

  return (
    <div className="mt-1 flex items-center gap-1">
      <select
        aria-label={labels.customFontsVariantWeight}
        value={String(pendingWeight)}
        onChange={(e) => setPendingWeight(Number(e.target.value))}
        style={COMPACT_CONTROL}
      >
        {WEIGHTS.map((w) => (
          <option key={w} value={String(w)}>
            {w}
          </option>
        ))}
      </select>
      <select
        aria-label={labels.customFontsVariantStyle}
        value={pendingStyle}
        onChange={(e) => setPendingStyle(e.target.value as CustomFontStyle)}
        style={COMPACT_CONTROL}
      >
        <option value="normal">{labels.customFontsVariantStyleNormal}</option>
        <option value="italic">{labels.customFontsVariantStyleItalic}</option>
      </select>
      <Button variant="outline" size="xs" icon={<Upload size={11} />} onClick={() => inputRef.current?.click()} aria-label={labels.customFontsUploadVariant}>
        {labels.customFontsUploadVariant}
      </Button>
      <input
        ref={inputRef}
        type="file"
        multiple
        accept=".woff2,.woff,.ttf,.otf,font/woff2,font/woff,font/ttf,font/otf"
        onChange={(e) => {
          const files = Array.from(e.target.files ?? []);
          if (files.length > 0) onPick(files, pendingWeight, pendingStyle);
          e.target.value = '';
        }}
        className="hidden"
        aria-hidden="true"
      />
    </div>
  );
}
