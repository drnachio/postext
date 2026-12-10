import { Kicker } from "@/components/brand/Kicker";
import { PART_CLASSES, type PartColor } from "@/components/brand/partColors";
import { cn } from "@/lib/utils";

/** A docs chapter opener: the guide's band in the part colour, sized for
 *  the content column — kicker, rule, title, the page description as the
 *  lead, the chapter number large at the outer edge and an ink foot. */
export function DocOpener({
  id,
  number,
  kicker,
  title,
  lead,
  color,
}: {
  id?: string;
  /** "3", or "3.2" for a page of a chapter. */
  number: string;
  kicker: string;
  title: string;
  lead?: string;
  color: PartColor;
}) {
  const c = PART_CLASSES[color];
  return (
    <header className={cn("relative isolate mb-5 overflow-hidden rounded-lg shadow-[0_18px_40px_-26px_rgba(14,16,20,0.45)]", c.band, c.onBand)}>
      <div className="relative px-6 pt-8 pb-7 md:px-9 md:pt-10 md:pb-8">
        <span
          aria-hidden="true"
          className={cn(
            // Floated into the corner, so kicker and title wrap around it.
            "display pointer-events-none float-end -me-1 -mt-9 mb-1 ms-3 select-none leading-[0.85] opacity-90 md:-mt-11",
            number.includes(".") ? "text-[4rem] md:text-[5.75rem]" : "text-[5.75rem] md:text-[8.25rem]",
          )}
        >
          {number}
        </span>
        <Kicker className="relative max-w-[75%] text-[0.64rem]">{kicker}</Kicker>
        <span aria-hidden="true" className="relative mt-3 block h-[3px] w-11 rounded-full bg-current" />
        <h1
          id={id}
          className="docs-heading display relative mt-4 text-[min(2rem,8vw)] sm:max-w-[80%] md:text-[2.55rem]"
          style={{ scrollMarginTop: "var(--docs-nav-h, 5rem)", textWrap: "balance" }}
        >
          {title}
        </h1>
        {lead && (
          <p className="relative mt-3.5 max-w-2xl font-body text-base leading-relaxed italic">{lead}</p>
        )}
      </div>
      <div aria-hidden="true" className="h-1.5 bg-night/90" />
    </header>
  );
}
