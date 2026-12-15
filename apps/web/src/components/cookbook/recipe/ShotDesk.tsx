"use client";

import { useRef, useState } from "react";
import { useTranslations } from "next-intl";
import { ChevronLeft, ChevronRight, Maximize2 } from "lucide-react";
import type { ShotImage } from "@/lib/cookbook/images";

/** A developer recipe's pictures of its running pen (`capture.shots`,
 *  #1781), on the light table's night desk in its place: one picture at a
 *  time in a window frame, its caption under it, ‹ › or ←/→ to step through,
 *  and a strip of numbered thumbnails. The pages alone would not show what
 *  the recipe builds (the marks, the popover, the selection), so the recipe
 *  page shows the tool at work. */
export function ShotDesk({
  shots,
  rtl = false,
  textHref,
  children,
}: {
  shots: ShotImage[];
  /** The site's direction: the arrows and the strip run with it. */
  rtl?: boolean;
  /** The recipe's Markdown rendition. */
  textHref?: string;
  /** The tombstone. */
  children?: React.ReactNode;
}) {
  const t = useTranslations("CookbookRecipe");
  const [current, setCurrent] = useState(0);
  const tabs = useRef<(HTMLButtonElement | null)[]>([]);
  const shot = shots[current];
  const last = shots.length - 1;
  const go = (delta: number) => setCurrent((i) => Math.min(last, Math.max(0, i + delta)));
  const forward = rtl ? "ArrowLeft" : "ArrowRight";
  const back = rtl ? "ArrowRight" : "ArrowLeft";
  const selectTab = (i: number) => {
    setCurrent(i);
    tabs.current[i]?.focus();
  };

  return (
    <section aria-label={t("shotsLabel")} className="cb-lt cb-shots on-night" dir={rtl ? "rtl" : "ltr"}>
      <div className="cb-lt-inner">
        <div
          id="cb-shot-stage"
          className="cb-shot-stage"
          role="group"
          tabIndex={0}
          aria-roledescription={t("carouselRole")}
          aria-label={t("shotsLabel")}
          onKeyDown={(event) => {
            if (event.target !== event.currentTarget) return;
            if (event.key === back) go(-1);
            else if (event.key === forward) go(1);
            else return;
            event.preventDefault();
          }}
        >
          {shots.length > 1 && (
            <button type="button" className="cb-lt-nav cb-shot-nav" onClick={() => go(-1)} disabled={current === 0} aria-label={t("prevShot")}>
              {rtl ? <ChevronRight aria-hidden="true" className="size-5" /> : <ChevronLeft aria-hidden="true" className="size-5" />}
            </button>
          )}
          <figure className="cb-shot" aria-roledescription={t("slideRole")} aria-label={t("shotOf", { n: current + 1, count: shots.length })}>
            <div className="cb-shot-window" style={{ "--ar": shot.w / shot.h } as React.CSSProperties}>
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img
                key={shot.n}
                src={shot.src}
                alt={shot.caption}
                width={shot.w}
                height={shot.h}
                decoding="async"
                loading={current === 0 ? "eager" : "lazy"}
                fetchPriority={current === 0 ? "high" : "auto"}
              />
            </div>
            <figcaption className="cb-shot-caption" aria-live="polite">
              <span className="cb-shot-step" aria-hidden="true">
                {String(shot.n).padStart(2, "0")}
              </span>
              <span>{shot.caption}</span>
            </figcaption>
          </figure>
          {shots.length > 1 && (
            <button type="button" className="cb-lt-nav cb-shot-nav" onClick={() => go(1)} disabled={current === last} aria-label={t("nextShot")}>
              {rtl ? <ChevronLeft aria-hidden="true" className="size-5" /> : <ChevronRight aria-hidden="true" className="size-5" />}
            </button>
          )}
        </div>

        <div className="cb-lt-bar">
          <p className="cb-lt-count">{t("shotOf", { n: current + 1, count: shots.length })}</p>
          <div className="cb-lt-links">
            <a className="cb-lt-link" href={shot.src} target="_blank" rel="noopener">
              <Maximize2 aria-hidden="true" className="size-3.5" />
              {t("fullSize")}
            </a>
            {textHref && (
              <a className="cb-lt-link" href={textHref}>
                {t("asText")} <span className="inline-block rtl:-scale-x-100">→</span>
              </a>
            )}
          </div>
        </div>

        {shots.length > 1 && (
          <div
            role="tablist"
            aria-label={t("shotsLabel")}
            className="cb-lt-film cb-shot-film"
            onKeyDown={(event) => {
              if (event.key === "Home") selectTab(0);
              else if (event.key === "End") selectTab(last);
              else if (event.key === forward) selectTab(Math.min(last, current + 1));
              else if (event.key === back) selectTab(Math.max(0, current - 1));
              else return;
              event.preventDefault();
            }}
          >
            {shots.map((s, i) => (
              <button
                key={s.n}
                ref={(el) => {
                  tabs.current[i] = el;
                }}
                type="button"
                role="tab"
                aria-selected={i === current}
                aria-controls="cb-shot-stage"
                tabIndex={i === current ? 0 : -1}
                aria-label={t("shotTab", { n: s.n, caption: s.caption })}
                className="cb-lt-film-tab cb-shot-tab"
                onClick={() => setCurrent(i)}
              >
                {/* eslint-disable-next-line @next/next/no-img-element */}
                <img src={s.thumb} alt="" width={180} height={Math.round((180 * s.h) / s.w)} loading="lazy" decoding="async" />
                <span className="cb-shot-tab-n" aria-hidden="true">
                  {s.n}
                </span>
              </button>
            ))}
          </div>
        )}

        {children}
      </div>
    </section>
  );
}
