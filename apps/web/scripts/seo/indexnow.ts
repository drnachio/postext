import {
  INDEXNOW_ENDPOINT,
  INDEXNOW_HOST,
  INDEXNOW_KEY,
  INDEXNOW_KEY_LOCATION,
  INDEXNOW_MAX_BATCH,
} from "../../src/lib/indexnow.ts";

const args = process.argv.slice(2);
const dryRun = args.includes("--dry-run");
const sinceIdx = args.indexOf("--since");
const since = sinceIdx >= 0 ? args[sinceIdx + 1] : undefined;
const sitemapIdx = args.indexOf("--sitemap");
const sitemapUrl =
  sitemapIdx >= 0 && args[sitemapIdx + 1]
    ? args[sitemapIdx + 1]!
    : `https://${INDEXNOW_HOST}/sitemap.xml`;

const res = await fetch(sitemapUrl, {
  headers: { "User-Agent": "PostextIndexNow/1.0" },
});
if (!res.ok) {
  throw new Error(`Failed to fetch ${sitemapUrl}: HTTP ${res.status}`);
}
const xml = await res.text();

const urls: string[] = [];
const urlBlockRe = /<url>([\s\S]*?)<\/url>/g;
for (const match of xml.matchAll(urlBlockRe)) {
  const block = match[1] ?? "";
  const loc = /<loc>([^<]+)<\/loc>/.exec(block)?.[1]?.trim();
  if (!loc) continue;
  if (since) {
    const lastmod = /<lastmod>([^<]+)<\/lastmod>/.exec(block)?.[1]?.trim() ?? "";
    if (lastmod.slice(0, 10) < since) continue;
  }
  urls.push(loc);
}

const unique = [...new Set(urls)];
console.log(
  `IndexNow: ${unique.length} URLs selected from ${sitemapUrl}${since ? ` (since ${since})` : ""}.`
);

if (unique.length === 0) {
  console.log("Nothing to submit.");
  process.exit(0);
}

if (dryRun) {
  console.log(`Dry run — keyLocation=${INDEXNOW_KEY_LOCATION}, sample:`, unique.slice(0, 5));
  process.exit(0);
}

// Verify the key file is live before submitting to IndexNow
const keyCheck = await fetch(INDEXNOW_KEY_LOCATION);
const keyBody = (await keyCheck.text()).trim();
if (!keyCheck.ok || keyBody !== INDEXNOW_KEY) {
  throw new Error(
    `IndexNow key verification failed at ${INDEXNOW_KEY_LOCATION}: HTTP ${keyCheck.status}`
  );
}

for (let i = 0; i < unique.length; i += INDEXNOW_MAX_BATCH) {
  const batch = unique.slice(i, i + INDEXNOW_MAX_BATCH);
  const submit = await fetch(INDEXNOW_ENDPOINT, {
    method: "POST",
    headers: { "Content-Type": "application/json; charset=utf-8" },
    body: JSON.stringify({
      host: INDEXNOW_HOST,
      key: INDEXNOW_KEY,
      keyLocation: INDEXNOW_KEY_LOCATION,
      urlList: batch,
    }),
  });
  const text = await submit.text();
  if (!submit.ok) {
    throw new Error(`IndexNow submission failed: HTTP ${submit.status} ${text}`);
  }
  console.log(
    `Submitted batch ${Math.floor(i / INDEXNOW_MAX_BATCH) + 1} (${batch.length} URLs) -> HTTP ${submit.status}`
  );
}
