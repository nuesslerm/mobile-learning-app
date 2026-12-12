export const INITIAL_BUNDLE_BYTES = 50_510_000;
export const INITIAL_IMAGE_BYTES = 134_900_000;

export function formatBytes(bytes: number): string {
  if (bytes === 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB'];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  if (i === 0) return `${bytes} B`;
  const value = bytes / 1024 ** i;
  return `${value.toFixed(value >= 10 ? 1 : 2)} ${units[i]}`;
}
