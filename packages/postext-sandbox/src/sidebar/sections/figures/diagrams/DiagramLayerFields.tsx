'use client';

// The fields of a diagram style layer (#1958): text, boxes, lines, groups,
// notes, spacing and colours. One component for the book's own layer, the
// layer of each diagram type and each theme of the book's: every field
// shows what the drawing takes until it is set.
import type { ColorValue, DiagramFill, DiagramPaintStyle, DiagramStyleLayer, Dimension, DimensionUnit } from 'postext';
import { useSandboxLabels } from '../../../../context/SandboxContext.js';
import { ColorPicker, DimensionInput, FieldGroup, FontPicker, NumberInput, SelectInput, ToggleSwitch } from '../../../../controls/index.js';
import { Plus, X } from '../../../../icons/index.js';
import { Button, IconButton } from '../../../../ui/index.js';

export type DiagramLook = DiagramPaintStyle & { dpi: number };

const UNITS: DimensionUnit[] = ['pt', 'mm', 'px'];

type Section = 'font' | 'node' | 'edge' | 'group' | 'note' | 'spacing';

/** `layer` with `section.field` set to `value`, or removed when undefined;
 *  an emptied section goes too. */
export function withLayerField(layer: DiagramStyleLayer | undefined, section: Section | null, field: string, value: unknown): DiagramStyleLayer | undefined {
  const next: Record<string, unknown> = { ...(layer ?? {}) };
  if (section === null) {
    if (value === undefined) delete next[field];
    else next[field] = value;
  } else {
    const inner: Record<string, unknown> = { ...((next[section] as Record<string, unknown> | undefined) ?? {}) };
    if (value === undefined) delete inner[field];
    else inner[field] = value;
    if (Object.keys(inner).length > 0) next[section] = inner;
    else delete next[section];
  }
  return Object.keys(next).length > 0 ? (next as DiagramStyleLayer) : undefined;
}

const hexValue = (hex: string | null | undefined): ColorValue => ({ hex: hex && hex !== 'none' ? hex : 'transparent', model: 'hex' });

export interface DiagramLayerFieldsProps {
  layer: DiagramStyleLayer | undefined;
  look: DiagramLook;
  onChange: (next: DiagramStyleLayer | undefined) => void;
  fieldIdPrefix: string;
}

export function DiagramLayerFields({ layer, look, onChange, fieldIdPrefix }: DiagramLayerFieldsProps) {
  const labels = useSandboxLabels();
  const pt = (px: number): Dimension => ({ value: Math.round(((px * 72) / look.dpi) * 100) / 100, unit: 'pt' });
  const get = (section: Section | null, field: string): unknown => {
    if (section === null) return (layer as Record<string, unknown> | undefined)?.[field];
    return ((layer as Record<string, Record<string, unknown> | undefined> | undefined)?.[section])?.[field];
  };
  const set = (section: Section | null, field: string, value: unknown) => onChange(withLayerField(layer, section, field, value));
  const unset = (section: Section | null, field: string) => get(section, field) === undefined;
  const reset = (section: Section | null, field: string) => set(section, field, undefined);

  const dim = (section: Section, field: string, label: string, px: number, min = 0, step = 0.25) => (
    <DimensionInput
      key={`${section}.${field}`}
      label={label}
      value={(get(section, field) as Dimension | undefined) ?? pt(px)}
      onChange={(v) => set(section, field, v)}
      min={min}
      step={step}
      units={UNITS}
      isDefault={unset(section, field)}
      onReset={() => reset(section, field)}
    />
  );
  const color = (section: Section | null, field: string, label: string, hex: string | null | undefined) => (
    <ColorPicker
      key={`${section}.${field}`}
      label={label}
      value={(get(section, field) as ColorValue | undefined) ?? hexValue(hex)}
      onChange={(v) => set(section, field, v)}
      isDefault={unset(section, field)}
      onReset={() => reset(section, field)}
      fieldId={`${fieldIdPrefix}-${section ?? 'layer'}-${field}`}
    />
  );
  /** A fill: a colour, or none at all. */
  const fill = (section: Section | null, field: string, label: string, hex: string | null | undefined) => {
    const raw = get(section, field) as DiagramFill | undefined;
    const none = raw === 'none' || (raw === undefined && (!hex || hex === 'none'));
    return (
      <div key={`${section}.${field}`}>
        {!none && color(section, field, label, hex)}
        <ToggleSwitch
          label={none ? `${label}: ${labels.diagramsNoFill}` : labels.diagramsNoFill}
          checked={none}
          onChange={(v) => set(section, field, v ? 'none' : hexValue(hex && hex !== 'none' ? hex : '#ffffff'))}
          isDefault={unset(section, field)}
          onReset={() => reset(section, field)}
        />
      </div>
    );
  };
  const toggle = (section: Section, field: string, label: string, value: boolean) => (
    <ToggleSwitch
      key={`${section}.${field}`}
      label={label}
      checked={(get(section, field) as boolean | undefined) ?? value}
      onChange={(v) => set(section, field, v)}
      isDefault={unset(section, field)}
      onReset={() => reset(section, field)}
    />
  );
  const weight = (field: string, label: string, value: number) => (
    <NumberInput
      key={`font.${field}`}
      label={label}
      value={(get('font', field) as number | undefined) ?? value}
      onChange={(v) => set('font', field, v)}
      min={100}
      max={900}
      step={100}
      isDefault={unset('font', field)}
      onReset={() => reset('font', field)}
    />
  );

  const palette = (layer?.palette ?? look.palette.map((hex) => hexValue(hex)));
  const setPalette = (next: ColorValue[]) => set(null, 'palette', next.length > 0 ? next : undefined);

  return (
    <>
      <FieldGroup title={labels.diagramsFontGroup}>
        <FontPicker
          label={labels.diagramsFontFamily}
          value={(get('font', 'family') as string | undefined) ?? look.font.family}
          onChange={(v) => set('font', 'family', v)}
          tooltip={labels.diagramsFontFamilyTooltip}
          isDefault={unset('font', 'family')}
          onReset={() => reset('font', 'family')}
        />
        {dim('font', 'size', labels.diagramsFontSize, look.font.size, 3)}
        {dim('font', 'labelSize', labels.diagramsLabelSize, look.font.labelSize, 3)}
        {dim('font', 'titleSize', labels.diagramsTitleSize, look.font.titleSize, 3)}
        {weight('weight', labels.diagramsFontWeight, look.font.weight)}
        {weight('titleWeight', labels.diagramsTitleWeight, look.font.titleWeight)}
        {color(null, 'textColor', labels.diagramsTextColor, look.text)}
        {fill(null, 'background', labels.diagramsBackground, look.background)}
      </FieldGroup>
      <FieldGroup title={labels.diagramsNodeGroup}>
        {fill('node', 'fill', labels.diagramsFill, look.node.fill)}
        {color('node', 'stroke', labels.diagramsStroke, look.node.stroke)}
        {dim('node', 'strokeWidth', labels.diagramsStrokeWidth, look.node.strokeWidth, 0, 0.05)}
        {dim('node', 'radius', labels.diagramsRadius, look.node.radius)}
        {dim('node', 'paddingX', labels.diagramsPaddingX, look.node.padX)}
        {dim('node', 'paddingY', labels.diagramsPaddingY, look.node.padY)}
        {dim('node', 'maxWidth', labels.diagramsMaxWidth, look.node.maxWidth, 10, 1)}
        {color('node', 'textColor', labels.diagramsTextColor, look.node.text)}
        {toggle('node', 'shadow', labels.diagramsShadow, look.node.shadow)}
        {toggle('node', 'dash', labels.diagramsDash, look.node.dash)}
      </FieldGroup>
      <FieldGroup title={labels.diagramsEdgeGroup}>
        {color('edge', 'color', labels.diagramsEdgeColor, look.edge.color)}
        {dim('edge', 'width', labels.diagramsEdgeWidth, look.edge.width, 0, 0.05)}
        <SelectInput
          label={labels.diagramsRouting}
          value={(get('edge', 'routing') as string | undefined) ?? look.edge.routing}
          variant="segmented"
          options={[
            { value: 'orthogonal', label: labels.diagramsRoutingOrthogonal },
            { value: 'spline', label: labels.diagramsRoutingSpline },
            { value: 'straight', label: labels.diagramsRoutingStraight },
          ]}
          onChange={(v) => set('edge', 'routing', v)}
          tooltip={labels.diagramsRoutingTooltip}
          isDefault={unset('edge', 'routing')}
          onReset={() => reset('edge', 'routing')}
        />
        {dim('edge', 'cornerRadius', labels.diagramsRadius, look.edge.cornerRadius)}
        <SelectInput
          label={labels.diagramsArrowHead}
          value={(get('edge', 'arrowHead') as string | undefined) ?? look.edge.arrowHead}
          variant="segmented"
          options={[
            { value: 'filled', label: labels.diagramsArrowHeadFilled },
            { value: 'open', label: labels.diagramsArrowHeadOpen },
            { value: 'line', label: labels.diagramsArrowHeadLine },
          ]}
          onChange={(v) => set('edge', 'arrowHead', v)}
          isDefault={unset('edge', 'arrowHead')}
          onReset={() => reset('edge', 'arrowHead')}
        />
        {dim('edge', 'capSize', labels.diagramsCapSize, look.edge.capSize)}
        {fill('edge', 'labelBackground', labels.diagramsLabelBackground, look.edge.labelBackground)}
        {color('edge', 'textColor', labels.diagramsTextColor, look.edge.text)}
      </FieldGroup>
      <FieldGroup title={labels.diagramsGroupGroup}>
        {fill('group', 'fill', labels.diagramsFill, look.group.fill)}
        {color('group', 'stroke', labels.diagramsStroke, look.group.stroke)}
        {dim('group', 'strokeWidth', labels.diagramsStrokeWidth, look.group.strokeWidth, 0, 0.05)}
        {color('group', 'textColor', labels.diagramsTextColor, look.group.text)}
        {dim('group', 'padding', labels.diagramsPadding, look.group.padding)}
        {dim('group', 'radius', labels.diagramsRadius, look.group.radius)}
        {toggle('group', 'dash', labels.diagramsDash, look.group.dash)}
        <SelectInput
          label={labels.diagramsTitleAlign}
          value={(get('group', 'titleAlign') as string | undefined) ?? look.group.titleAlign}
          variant="segmented"
          options={[
            { value: 'left', label: labels.alignLeft },
            { value: 'center', label: labels.alignCenter },
          ]}
          onChange={(v) => set('group', 'titleAlign', v)}
          isDefault={unset('group', 'titleAlign')}
          onReset={() => reset('group', 'titleAlign')}
        />
      </FieldGroup>
      <FieldGroup title={labels.diagramsNoteGroup}>
        {fill('note', 'fill', labels.diagramsFill, look.note.fill)}
        {color('note', 'stroke', labels.diagramsStroke, look.note.stroke)}
        {color('note', 'textColor', labels.diagramsTextColor, look.note.text)}
      </FieldGroup>
      <FieldGroup title={labels.diagramsSpacingGroup}>
        {dim('spacing', 'node', labels.diagramsSpacingNode, look.spacing.node)}
        {dim('spacing', 'rank', labels.diagramsSpacingRank, look.spacing.rank)}
      </FieldGroup>
      <FieldGroup title={labels.diagramsPalette} description={labels.diagramsPaletteTooltip}>
        {palette.map((c, i) => (
          <div key={i} className="flex items-end gap-1">
            <div className="min-w-0 flex-1">
              <ColorPicker
                label={`${labels.diagramsPalette} ${i + 1}`}
                value={c}
                onChange={(v) => setPalette(palette.map((x, k) => (k === i ? v : x)))}
                isDefault={layer?.palette === undefined}
                fieldId={`${fieldIdPrefix}-palette-${i}`}
              />
            </div>
            <IconButton label={labels.diagramsPaletteRemove} icon={<X size={12} />} onClick={() => setPalette(palette.filter((_, k) => k !== i))} />
          </div>
        ))}
        <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={() => setPalette([...palette, hexValue('#888888')])} className="mt-1">
          {labels.diagramsPaletteAdd}
        </Button>
      </FieldGroup>
    </>
  );
}
