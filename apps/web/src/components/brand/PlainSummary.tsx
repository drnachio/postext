import { cn } from "@/lib/utils";

/** "In short": the page again in plain words, for readers who do not know
 *  the jargon (WCAG 3.1.5 Reading Level). A labelled region with a small
 *  tracked heading over a short paragraph, ruled in the page's accent. */
export function PlainSummary({
  id,
  heading,
  children,
  className,
  ink = "text-brand",
  rule = "border-s-brand",
}: {
  /** The heading's id, which labels the region. */
  id: string;
  heading: string;
  children: React.ReactNode;
  className?: string;
  /** Text colour class of the heading (a ≥7:1 token). */
  ink?: string;
  /** Colour class of the rule at the start edge. */
  rule?: string;
}) {
  return (
    <section
      aria-labelledby={id}
      className={cn(
        "rounded-e-md border border-s-4 border-rule bg-surface px-5 py-4.5 shadow-[0_10px_24px_-22px_rgba(14,16,20,0.3)] md:px-6 md:py-5",
        rule,
        className,
      )}
    >
      <h2 id={id} className={cn("kicker flex items-center gap-2 text-[0.72rem]", ink)}>
        <span aria-hidden="true" className="size-2 shrink-0 rounded-[2px] bg-current" />
        {heading}
      </h2>
      <p className="mt-2.5 max-w-[70ch] font-body text-base leading-[1.7] text-foreground">{children}</p>
    </section>
  );
}
