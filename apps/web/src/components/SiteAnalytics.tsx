"use client";

import { Analytics } from "@vercel/analytics/next";
import { isEmbedded } from "@/lib/embed";

/** Page-view counts, left out for a visit embedded in another site with
 *  `?embed=1` (#1938): that visit belongs to the host page. */
export function SiteAnalytics() {
  return <Analytics beforeSend={(event) => (isEmbedded() ? null : event)} />;
}
