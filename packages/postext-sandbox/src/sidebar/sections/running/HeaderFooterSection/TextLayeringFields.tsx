'use client';

// A composed page's decoration text and the frames (#1189, #2276): whether
// it is painted over them, and whether the overlap check leaves it out.
import type { DesignTextElement } from 'postext';
import { useSandboxLabels } from '../../../../context/SandboxContext.js';
import { ToggleSwitch } from '../../../../controls/index.js';

interface Props {
  raw: DesignTextElement;
  /** Whether the text paints over the frames when `over` is unset (a
   *  module's texts do). */
  overDefault: boolean;
  update: (partial: Partial<DesignTextElement>) => void;
}

export function TextLayeringFields({ raw, overDefault, update }: Props) {
  const labels = useSandboxLabels();
  return (
    <>
      {/* Over the frames (#1189): a module's texts by default, so its
          boxes' fills do not hide them. */}
      <ToggleSwitch
        label={labels.designTextOver}
        tooltip={labels.designTextOverTooltip}
        checked={raw.over ?? overDefault}
        onChange={(v) => update({ over: v })}
        isDefault={raw.over === undefined}
        onReset={() => update({ over: undefined })}
      />
      {raw.over === undefined && (
        <p className="mb-2 text-[0.7rem] text-(--slate)" data-text-over-default="">
          {overDefault ? labels.designTextOverDefaultOn : labels.designTextOverDefaultOff}
        </p>
      )}
      {/* Left out of the decorationOverlap check (#2276): laid under or over
          the frames' content on purpose. */}
      <ToggleSwitch
        label={labels.designTextOverlapAllow}
        tooltip={labels.designTextOverlapAllowTooltip}
        checked={raw.overlap === 'allow'}
        onChange={(v) => update({ overlap: v ? 'allow' : undefined })}
        isDefault={raw.overlap === undefined}
        onReset={() => update({ overlap: undefined })}
      />
    </>
  );
}
