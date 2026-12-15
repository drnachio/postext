import { twMerge } from 'tailwind-merge';

export type ClassValue =
  | string
  | number
  | bigint
  | boolean
  | null
  | undefined
  | ClassValue[]
  | { [className: string]: unknown };

function flatten(input: ClassValue, out: string[]): void {
  if (!input || typeof input === 'boolean') return;
  if (typeof input === 'string' || typeof input === 'number' || typeof input === 'bigint') {
    out.push(String(input));
  } else if (Array.isArray(input)) {
    for (let i = 0; i < input.length; i++) flatten(input[i], out);
  } else {
    for (const key in input) {
      if (Object.hasOwn(input, key) && input[key]) out.push(key);
    }
  }
}

/** Merge Tailwind utility classes, letting later classes win over earlier
 *  conflicting ones (e.g. a caller's `px-2` over a primitive's `px-3`). */
export function cn(...inputs: ClassValue[]): string {
  const parts: string[] = [];
  for (let i = 0; i < inputs.length; i++) flatten(inputs[i], parts);
  return twMerge(parts.join(' '));
}
