/** Bound both the number of results and the length of their primary
 *  strings. Count UTF-16 code units, independent of the JS heap format.
 *  An outline already occurs in the SVG, as does each fallback letter. */
export class FormulaCache<T> {
  private readonly rows = new Map<string, { value: T; units: number }>();
  private used = 0;

  constructor(private readonly maxUnits: number) {}

  get(key: string): T | undefined {
    const row = this.rows.get(key);
    if (!row) return undefined;
    this.rows.delete(key);
    this.rows.set(key, row);
    return row.value;
  }

  put(key: string, value: T, markup: string): void {
    const units = key.length + markup.length;
    const previous = this.rows.get(key);
    if (previous) {
      this.used -= previous.units;
      this.rows.delete(key);
    }
    if (units > this.maxUnits) return;
    while (this.rows.size >= 4096 || this.used + units > this.maxUnits) {
      const oldest = this.rows.keys().next().value!;
      this.used -= this.rows.get(oldest)!.units;
      this.rows.delete(oldest);
    }
    this.rows.set(key, { value, units });
    this.used += units;
  }

  clear(): void {
    this.rows.clear();
    this.used = 0;
  }
}
