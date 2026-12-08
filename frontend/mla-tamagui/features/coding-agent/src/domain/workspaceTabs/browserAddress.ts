const LOOPBACK = /^(localhost|127\.0\.0\.1|\[::1\])(:\d+)?(\/|$)/i;

/** What the address bar sends: a typed host gets https, except the executor's own loopback, where a dev server speaks plain http. */
export function browserAddress(raw: string): string {
  const text = raw.trim();
  if (/^https?:\/\//i.test(text)) return text;
  return (LOOPBACK.test(text) ? 'http://' : 'https://') + text;
}
