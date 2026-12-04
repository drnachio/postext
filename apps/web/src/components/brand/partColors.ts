/** The guide's three part colours, and the night of its cover for the
 *  Cookbook's part IV (For developers, #1767). Each landing chapter and docs
 *  section takes one, the way `:::part{palette="band=…"}` recolours a part. */
export type PartColor = "blue" | "gilt" | "vermilion" | "night";

/** Tailwind classes per part colour: the band fill, the accent for text on
 *  the page (theme-aware) and the stripe/rule fill. */
export const PART_CLASSES: Record<
  PartColor,
  { band: string; text: string; fill: string; soft: string; onBand: string }
> = {
  blue: {
    band: "bg-blue",
    text: "text-accent-blue",
    fill: "bg-blue",
    soft: "bg-blue/10",
    onBand: "text-white",
  },
  gilt: {
    // White on the guide's deep gilt is under 4.5:1; night on bright gilt
    // keeps small type on the band readable.
    band: "bg-gold",
    text: "text-gilt",
    fill: "bg-gold",
    soft: "bg-gold/12",
    onBand: "text-night",
  },
  vermilion: {
    band: "bg-red-band",
    text: "text-vermilion",
    fill: "bg-red-band",
    soft: "bg-red/10",
    onBand: "text-white",
  },
  night: {
    // The guide's night cover. On the dark theme's page the band lifts to
    // its surface so it still reads as a band; text and stripes take the
    // foreground (ink on paper, cream on night), which every reading
    // preference already holds at AAA. Cream on night is 17:1, cream on
    // surface-2 13:1.
    band: "bg-night dark:bg-surface-2",
    text: "text-foreground",
    fill: "bg-night dark:bg-mist",
    soft: "bg-night/8 dark:bg-mist/12",
    onBand: "text-cream",
  },
};
