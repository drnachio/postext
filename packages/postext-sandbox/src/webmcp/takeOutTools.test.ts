import { describe, expect, it } from 'vitest';
import { generateEphemeralId } from '../storage/ephemeral.js';
import { ToolError, type WebMcpTool } from './modelContext.js';
import { bookTakenOut, guardTakeOutTools, toolMayRun } from './takeOutTools.js';

// With a proofreader's book on screen, the tools that would export it,
// copy it, keep its design or draw its pages say no; the rest run.

const eph = generateEphemeralId();

describe('bookTakenOut', () => {
  it('names the book each exporting or copying call takes out', () => {
    expect(bookTakenOut('sandbox_export', { format: 'pdf' }, eph)).toBe(eph);
    expect(bookTakenOut('sandbox_export', { format: 'postext', book: { kind: 'project', id: 'p1' } }, eph)).toBe('p1');
    expect(bookTakenOut('sandbox_export', { format: 'postext', book: { kind: 'sample', id: 's' } }, eph)).toBeNull();
    expect(bookTakenOut('sandbox_save_book', { action: 'copy_current' }, eph)).toBe(eph);
    expect(bookTakenOut('sandbox_save_book', { action: 'duplicate', kind: 'project', id: 'p1' }, eph)).toBe('p1');
    expect(bookTakenOut('sandbox_save_book', { action: 'new_blank' }, eph)).toBeUndefined();
    expect(bookTakenOut('sandbox_save_design', { name: 'x' }, eph)).toBe(eph);
    expect(bookTakenOut('sandbox_save_design', { name: 'x', from: 'p1' }, eph)).toBe('p1');
    expect(bookTakenOut('sandbox_export_design', {}, eph)).toBe(eph);
    expect(bookTakenOut('sandbox_export_design', { design: 'saved:1' }, eph)).toBeUndefined();
    expect(bookTakenOut('sandbox_cover_export', { format: 'pdf' }, eph)).toBe(eph);
    expect(bookTakenOut('sandbox_render_page', {}, eph)).toBe(eph);
    expect(bookTakenOut('sandbox_read_text', {}, eph)).toBeUndefined();
  });

  it('lets a call run unless it takes out an ephemeral book', () => {
    expect(toolMayRun('sandbox_export', { format: 'pdf' }, eph)).toBe(false);
    expect(toolMayRun('sandbox_export', { format: 'pdf' }, 'p1')).toBe(true);
    expect(toolMayRun('sandbox_export', { format: 'postext', book: { kind: 'project', id: 'p1' } }, eph)).toBe(true);
    expect(toolMayRun('sandbox_read_text', {}, eph)).toBe(true);
  });
});

describe('guardTakeOutTools', () => {
  const tool = (name: string): WebMcpTool => ({ name, description: '', inputSchema: { type: 'object' }, execute: () => 'ran' });

  it('refuses with a ToolError, and runs the rest', async () => {
    let onScreen: string | null = eph;
    const [exportTool, readTool] = guardTakeOutTools([tool('sandbox_export'), tool('sandbox_read_text')], () => onScreen);
    expect(() => exportTool!.execute({ format: 'pdf' }, {})).toThrow(ToolError);
    expect(readTool!.execute({}, {})).toBe('ran');
    onScreen = 'p1';
    expect(exportTool!.execute({ format: 'pdf' }, {})).toBe('ran');
  });
});
