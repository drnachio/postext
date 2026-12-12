'use client';

import { Switch } from '../../ui/inputs/switch.js';
import { FieldRow } from '../FieldRow.js';
import { useFieldIds } from '../fieldContext.js';

interface ToggleSwitchProps {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  tooltip?: string;
  isDefault?: boolean;
  onReset?: () => void;
  /** Greyed out and not switched; `hint` says why. */
  disabled?: boolean;
  /** One line under the switch (why it is off limits). */
  hint?: string;
}

export function ToggleSwitch({ label, checked, onChange, tooltip, isDefault, onReset, disabled, hint }: ToggleSwitchProps) {
  const muted = isDefault ?? false;
  return (
    <FieldRow label={label} tooltip={tooltip} isDefault={muted} onReset={onReset} hint={hint} extraTerms={hint ? [hint] : undefined}>
      <SwitchControl label={label} checked={checked} onChange={onChange} muted={muted} disabled={disabled} />
    </FieldRow>
  );
}

function SwitchControl({ label, checked, onChange, muted, disabled }: { label: string; checked: boolean; onChange: (v: boolean) => void; muted: boolean; disabled?: boolean }) {
  const ids = useFieldIds();
  return (
    <Switch
      id={ids?.controlId}
      ariaLabelledBy={ids?.labelId}
      ariaDescribedBy={ids?.descriptionId}
      ariaLabel={label}
      checked={checked}
      onCheckedChange={onChange}
      muted={muted}
      disabled={disabled}
    />
  );
}
