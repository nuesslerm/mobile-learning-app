const MS = { d: 86_400_000, h: 3_600_000, m: 60_000, s: 1000, ms: 1 };

export function parseDuration(text) {
  const wrong = () => new RangeError(`not a duration: ${text}`);
  const trimmed = text.trim();
  if (/^\d+(\.\d+)?$/.test(trimmed)) return Number(trimmed);
  if (!/^(\d+(\.\d+)?(ms|[dhms])\s*)+$/.test(trimmed)) throw wrong();
  const seen = new Set();
  let total = 0;
  for (const [, number, , unit] of trimmed.matchAll(/(\d+(\.\d+)?)(ms|[dhms])/g)) {
    if (seen.has(unit)) throw wrong();
    seen.add(unit);
    total += Number(number) * MS[unit];
  }
  return total;
}
