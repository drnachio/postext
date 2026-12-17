/*!
 * Lean in-house SVG icon components for Postext Sandbox.
 *
 * Icon geometries are sourced from Lucide Icons (https://lucide.dev),
 * ISC License — Copyright (c) 2026 Lucide Icons and Contributors.
 * Portions derived from Feather Icons (https://feathericons.com),
 * MIT License — Copyright (c) 2013-present Cole Bemis.
 */

import {
  createElement,
  forwardRef,
  type ForwardRefExoticComponent,
  type RefAttributes,
  type SVGProps,
} from 'react';

export type IconTag = 'path' | 'circle' | 'ellipse' | 'line' | 'rect';
export type IconElement = readonly [tag: IconTag, attrs: Readonly<Record<string, string | number>>];
/** Shorthand: a plain string represents `<path d="..." />`. */
export type IconNode = string | IconElement;

export interface LucideIconProps extends SVGProps<SVGSVGElement> {
  size?: number | string;
  strokeWidth?: number | string;
  absoluteStrokeWidth?: boolean;
}

export type LucideIcon = ForwardRefExoticComponent<LucideIconProps & RefAttributes<SVGSVGElement>>;

export function createIcon(displayName: string, nodes: readonly IconNode[]): LucideIcon {
  const Icon = forwardRef<SVGSVGElement, LucideIconProps>(function LucideSvgIcon(
    {
      size = 24,
      width,
      height,
      color = 'currentColor',
      fill = 'none',
      strokeWidth = 2,
      absoluteStrokeWidth = false,
      className,
      children,
      ...rest
    },
    ref,
  ) {
    const resolvedStrokeWidth = absoluteStrokeWidth ? (Number(strokeWidth) * 24) / Number(size) : strokeWidth;
    const hasA11y = Boolean(rest['aria-label'] || rest['aria-labelledby'] || rest.role || children);
    return (
      <svg
        ref={ref}
        xmlns="http://www.w3.org/2000/svg"
        width={width ?? size}
        height={height ?? size}
        viewBox="0 0 24 24"
        fill={fill}
        stroke={color}
        strokeWidth={resolvedStrokeWidth}
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden={hasA11y ? undefined : true}
        className={className}
        {...rest}
      >
        {nodes.map((node, i) =>
          typeof node === 'string'
            ? createElement('path', { d: node, key: i })
            : createElement(node[0], { ...node[1], key: i }),
        )}
        {children}
      </svg>
    );
  });
  Icon.displayName = displayName;
  return Icon;
}
