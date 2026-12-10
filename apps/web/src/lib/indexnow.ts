export const INDEXNOW_SITE_URL = "https://postext.dev";
export const INDEXNOW_KEY = "42e1da89870f7857ca7bbe81c0f9eefe";
export const INDEXNOW_HOST = new URL(INDEXNOW_SITE_URL).host;
export const INDEXNOW_KEY_LOCATION = `${INDEXNOW_SITE_URL}/${INDEXNOW_KEY}.txt`;
export const INDEXNOW_ENDPOINT = "https://api.indexnow.org/indexnow";
export const INDEXNOW_MAX_BATCH = 10_000;

export interface IndexNowPayload {
  host: string;
  key: string;
  keyLocation: string;
  urlList: string[];
}

export function buildIndexNowPayloads(urls: readonly string[]): IndexNowPayload[] {
  const unique = [...new Set(urls.filter((u) => u.startsWith(`${INDEXNOW_SITE_URL}/`)))];
  const payloads: IndexNowPayload[] = [];
  for (let i = 0; i < unique.length; i += INDEXNOW_MAX_BATCH) {
    payloads.push({
      host: INDEXNOW_HOST,
      key: INDEXNOW_KEY,
      keyLocation: INDEXNOW_KEY_LOCATION,
      urlList: unique.slice(i, i + INDEXNOW_MAX_BATCH),
    });
  }
  return payloads;
}
