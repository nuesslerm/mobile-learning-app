export const DEFAULT_PROFILE = {
  displayName: 'Ada Lovelace',
  account: 'ada@example.com',
} as const;

export function formatProfileField(value: string, emptyFallback: string): string {
  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : emptyFallback;
}
