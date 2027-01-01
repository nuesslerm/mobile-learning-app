export function pageWindow(current, total, size) {
  const length = Math.min(size, total);
  const at = Math.min(Math.max(current, 1), total);
  const start = Math.min(Math.max(at - Math.floor((size - 1) / 2), 1), total - length + 1);
  return Array.from({ length }, (_, i) => start + i);
}
