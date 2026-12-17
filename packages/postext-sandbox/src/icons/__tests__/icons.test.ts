import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import * as icons from '../index.js';

describe('sandbox icons', () => {
  it('renders every exported icon as a valid 24x24 SVG with default attributes', () => {
    const entries = Object.entries(icons).filter(([name]) => name !== 'createIcon');
    expect(entries.length).toBe(186);

    for (const [name, Icon] of entries) {
      const html = renderToStaticMarkup(createElement(Icon as icons.LucideIcon));
      expect(html, `${name} should render an <svg>`).toMatch(/^<svg /);
      expect(html).toContain('viewBox="0 0 24 24"');
      expect(html).toContain('width="24"');
      expect(html).toContain('height="24"');
      expect(html).toContain('stroke="currentColor"');
      expect(html).toContain('stroke-width="2"');
      expect(html).toContain('aria-hidden="true"');
      expect(html).toMatch(/<(path|circle|ellipse|line|rect) /);
    }
  });

  it('supports size, color, strokeWidth, absoluteStrokeWidth, className, and accessibility props', () => {
    const custom = renderToStaticMarkup(
      createElement(icons.AlertTriangle, {
        size: 16,
        color: '#ff0000',
        strokeWidth: 2,
        absoluteStrokeWidth: true,
        className: 'warn-icon',
        'aria-label': 'Warning',
      }),
    );
    expect(custom).toContain('width="16"');
    expect(custom).toContain('height="16"');
    expect(custom).toContain('stroke="#ff0000"');
    expect(custom).toContain('stroke-width="3"');
    expect(custom).toContain('class="warn-icon"');
    expect(custom).toContain('aria-label="Warning"');
    expect(custom).not.toContain('aria-hidden="true"');
  });

  it('aliases point to the same component', () => {
    expect(icons.AlertTriangle).toBe(icons.TriangleAlert);
    expect(icons.CheckCircle2).toBe(icons.CircleCheck);
    expect(icons.Columns).toBe(icons.Columns2);
    expect(icons.Image).toBe(icons.ImageIcon);
    expect(icons.TextWrap).toBe(icons.WrapText);
  });
});
