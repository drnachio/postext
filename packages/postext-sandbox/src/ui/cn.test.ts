import { describe, expect, it } from 'vitest';
import { cn } from './cn.js';

describe('cn', () => {
  it('flattens strings, arrays, objects, numbers and ignores falsy values', () => {
    expect(cn('a', false, null, undefined, '', 'b')).toBe('a b');
    expect(cn(['flex', ['items-center', false]], { 'gap-1': true, 'gap-2': false })).toBe('flex items-center gap-1');
    expect(cn('px-2', ['px-3'])).toBe('px-3');
    expect(cn()).toBe('');
    expect(cn('   ')).toBe('');
  });

  it('isolates variant prefixes including arbitrary, container and custom variants', () => {
    expect(cn('bg-(--surface) hover:bg-(--background)')).toBe('bg-(--surface) hover:bg-(--background)');
    expect(cn('hover:bg-(--surface) hover:bg-(--background)')).toBe('hover:bg-(--background)');
    expect(cn('h-7 pt-large:h-11 h-auto')).toBe('pt-large:h-11 h-auto');
    expect(cn('data-[state=open]:bg-(--surface) data-[state=open]:bg-(--brand)')).toBe('data-[state=open]:bg-(--brand)');
    expect(cn('[&>svg]:size-4 [&>svg]:size-5')).toBe('[&>svg]:size-5');
    expect(cn('w-full @[260px]:w-auto')).toBe('w-full @[260px]:w-auto');
    expect(cn('group-hover/tag:border-(--rule) group-hover/tag:border-(--brand-hover)')).toBe(
      'group-hover/tag:border-(--brand-hover)',
    );
    expect(cn('hover:bg-(--surface) enabled:hover:bg-(--surface)')).toBe(
      'hover:bg-(--surface) enabled:hover:bg-(--surface)',
    );
  });

  it('handles Tailwind v4 trailing and leading important modifiers', () => {
    expect(cn('h-7 h-full!')).toBe('h-7 h-full!');
    expect(cn('h-7! h-full!')).toBe('h-full!');
    expect(cn('h-7! h-full')).toBe('h-7! h-full');
    expect(cn('!px-2 !px-4')).toBe('!px-4');
    expect(cn('border-0 border-s! border-(--rule)!')).toBe('border-0 border-s! border-(--rule)!');
    expect(cn('first:border-s-0! min-[640px]:first:border-s!')).toBe(
      'first:border-s-0! min-[640px]:first:border-s!',
    );
  });

  it('distinguishes text size, color, alignment, wrap and overflow', () => {
    expect(
      cn('text-xs text-(--slate) text-[11px] text-center text-(--foreground)'),
    ).toBe('text-[11px] text-center text-(--foreground)');
    expect(cn('text-start text-center text-end')).toBe('text-end');
    expect(cn('text-wrap text-nowrap text-balance')).toBe('text-balance');
    expect(cn('text-ellipsis text-clip')).toBe('text-clip');
    expect(cn('text-[12px] text-[color:var(--brand)]')).toBe('text-[12px] text-[color:var(--brand)]');
    expect(cn('text-[length:var(--sz)] text-xs')).toBe('text-xs');
    expect(cn('text-xs text-[length:var(--sz)]')).toBe('text-[length:var(--sz)]');
    expect(cn('text-(--slate) text-white text-current text-black/55')).toBe('text-black/55');
    expect(cn('leading-none text-xs/4')).toBe('text-xs/4');
    expect(cn('text-xs/4 leading-none')).toBe('text-xs/4 leading-none');
    expect(cn('leading-[16px] text-[10px]')).toBe('text-[10px]');
  });

  it('distinguishes border width, side width, style, color and collapse', () => {
    expect(cn('border border-dashed border-(--slate)')).toBe('border border-dashed border-(--slate)');
    expect(cn('border border-0')).toBe('border-0');
    expect(cn('border-0 border-s')).toBe('border-0 border-s');
    expect(cn('border-t border')).toBe('border');
    expect(cn('border-s border-s-2')).toBe('border-s-2');
    expect(cn('border-s border-x')).toBe('border-x');
    expect(cn('border-(--pt-control-border) border-(--brand)')).toBe('border-(--brand)');
    expect(cn('border-solid border-dashed border-none')).toBe('border-none');
    expect(cn('border-collapse border')).toBe('border-collapse border');
    expect(cn('border-t-(--rule) border-t')).toBe('border-t-(--rule) border-t');
  });

  it('resolves padding and margin shorthands, axes, negative values and custom pt-* classes', () => {
    expect(cn('px-3 py-1.5 p-0')).toBe('p-0');
    expect(cn('p-0 px-3')).toBe('p-0 px-3');
    expect(cn('px-3 pe-1 ps-3')).toBe('px-3 pe-1 ps-3');
    expect(cn('pe-1 px-3')).toBe('px-3');
    expect(cn('pt-1 pb-1 py-2')).toBe('py-2');
    expect(cn('px-3 p-2 pl-4')).toBe('p-2 pl-4');
    expect(cn('-mx-1.5 mx-3')).toBe('mx-3');
    expect(cn('mx-3 -mx-1.5')).toBe('-mx-1.5');
    expect(cn('mb-0.5 mb-0')).toBe('mb-0');
    expect(cn('ms-1 me-1 mx-2')).toBe('mx-2');
    // Custom postext classes prefixed with `pt-` must never collide with padding-top
    expect(cn('pt-caps pt-0.5')).toBe('pt-caps pt-0.5');
    expect(cn('pt-0.5 pt-caps pt-2')).toBe('pt-caps pt-2');
    expect(cn('pt-scroll pt-2')).toBe('pt-scroll pt-2');
  });

  it('resolves sizing, inset, gap, overflow, rounded and transform shorthands', () => {
    expect(cn('w-4 h-4 size-6')).toBe('size-6');
    expect(cn('size-6 w-4')).toBe('size-6 w-4');
    expect(cn('min-w-0 min-w-40')).toBe('min-w-40');
    expect(cn('w-(--pt-field-w) w-full')).toBe('w-full');
    expect(cn('top-1 inset-0')).toBe('inset-0');
    expect(cn('inset-0 top-1')).toBe('inset-0 top-1');
    expect(cn('start-0 inset-x-0')).toBe('inset-x-0');
    expect(cn('gap-x-1 gap-1')).toBe('gap-1');
    expect(cn('gap-1 gap-x-1')).toBe('gap-1 gap-x-1');
    expect(cn('overflow-y-auto overflow-hidden')).toBe('overflow-hidden');
    expect(cn('overflow-hidden overflow-y-auto overflow-x-hidden')).toBe(
      'overflow-hidden overflow-y-auto overflow-x-hidden',
    );
    expect(cn('rounded-br rounded-md')).toBe('rounded-md');
    expect(cn('rounded-md rounded-br')).toBe('rounded-md rounded-br');
    expect(cn('rounded rounded-md rounded-[1px]')).toBe('rounded-[1px]');
    expect(cn('translate-x-4 -translate-x-4')).toBe('-translate-x-4');
    expect(cn('rtl:-scale-x-100 rtl:-rotate-90')).toBe('rtl:-scale-x-100 rtl:-rotate-90');
  });

  it('resolves display, position, flex, layout, font, outline, ring, cursor and visual utilities', () => {
    expect(cn('flex inline-flex block hidden')).toBe('hidden');
    expect(cn('static relative absolute fixed sticky')).toBe('sticky');
    expect(cn('flex flex-col flex-wrap')).toBe('flex flex-col flex-wrap');
    expect(cn('flex-row flex-col')).toBe('flex-col');
    expect(cn('shrink-0 flex-1')).toBe('flex-1');
    expect(cn('shrink-0 shrink')).toBe('shrink');
    expect(cn('grow grow-0')).toBe('grow-0');
    expect(cn('items-center items-start')).toBe('items-start');
    expect(cn('justify-center justify-start')).toBe('justify-start');
    expect(cn('self-end self-auto')).toBe('self-auto');
    expect(cn('font-medium font-mono font-semibold')).toBe('font-mono font-semibold');
    expect(cn('outline-none outline-2 outline-offset-1 -outline-offset-2 outline-(--brand)')).toBe(
      'outline-none outline-2 -outline-offset-2 outline-(--brand)',
    );
    expect(cn('ring-1 ring-2 ring-(--brand) ring-inset')).toBe('ring-2 ring-(--brand) ring-inset');
    expect(cn('cursor-pointer cursor-default cursor-grab cursor-grabbing')).toBe('cursor-grabbing');
    expect(cn('opacity-50 opacity-40')).toBe('opacity-40');
    expect(cn('z-0 z-10 z-50')).toBe('z-50');
    expect(cn('shadow-sm shadow-md')).toBe('shadow-md');
    expect(cn('transition-colors transition-transform transition-[left]')).toBe('transition-[left]');
    expect(cn('select-none select-text')).toBe('select-text');
    expect(cn('pointer-events-none pointer-events-auto')).toBe('pointer-events-auto');
    expect(cn('whitespace-nowrap whitespace-normal')).toBe('whitespace-normal');
    expect(cn('overflow-x-hidden whitespace-nowrap truncate')).toBe('truncate');
    expect(cn('[text-wrap:pretty] [text-wrap:balance]')).toBe('[text-wrap:balance]');
  });

  it('matches real postext-sandbox UI primitive overrides', () => {
    // Button + ProposalButtons override
    expect(
      cn(
        'inline-flex shrink-0 cursor-pointer items-center justify-center rounded font-medium whitespace-nowrap h-[24px] px-[8px]',
        'h-auto max-w-full shrink whitespace-normal py-0.5 text-start',
      ),
    ).toBe(
      'inline-flex cursor-pointer items-center justify-center rounded font-medium px-[8px] h-auto max-w-full shrink whitespace-normal py-0.5 text-start',
    );
    // IconButton active + destructive states
    expect(
      cn(
        'bg-transparent text-(--slate) enabled:hover:text-(--foreground) enabled:hover:bg-(--surface)',
        'text-(--brand) bg-(--surface) enabled:hover:text-(--brand)',
      ),
    ).toBe('enabled:hover:bg-(--surface) text-(--brand) bg-(--surface) enabled:hover:text-(--brand)');
    // PanelHeader + ResourceDetail override
    expect(
      cn(
        'flex h-9 pt-large:min-h-12 shrink-0 items-center justify-between gap-2 border-b px-3',
        'flex min-w-0 flex-1 items-center gap-1',
      ),
    ).toBe('h-9 pt-large:min-h-12 justify-between border-b px-3 flex min-w-0 flex-1 items-center gap-1');
  });
});
