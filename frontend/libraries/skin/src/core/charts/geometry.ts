/** A chart's value scale: its ends and the round values its grid lines and axis labels sit at. */
export interface AxisScale {
  min: number;
  max: number;
  ticks: number[];
}

function niceStep(span: number, count: number): number {
  const raw = span / Math.max(1, count);
  const magnitude = 10 ** Math.floor(Math.log10(raw));
  const fraction = raw / magnitude;
  const nice = fraction <= 1 ? 1 : fraction <= 2 ? 2 : fraction <= 2.5 ? 2.5 : fraction <= 5 ? 5 : 10;
  return nice * magnitude;
}

/** A scale over the values and the extra marks (rules, a band), with about `count` round grid steps; from zero when asked or when nothing is below it. */
export function axisScale(values: readonly number[], extra: readonly number[] = [], fromZero = false, count = 4): AxisScale {
  const all = [...values, ...extra].filter(Number.isFinite);
  if (all.length === 0) return { min: 0, max: 1, ticks: [0, 1] };
  let lo = Math.min(...all);
  let hi = Math.max(...all);
  if (fromZero) {
    lo = Math.min(0, lo);
    hi = Math.max(0, hi);
  }
  if (hi === lo) {
    const pad = hi === 0 ? 1 : Math.abs(hi) * 0.1;
    hi += pad;
    lo = fromZero && lo >= 0 ? 0 : lo - pad;
  }
  const step = niceStep(hi - lo, count);
  const min = Math.floor(lo / step) * step;
  const max = Math.ceil(hi / step) * step;
  const ticks: number[] = [];
  for (let v = min; v <= max + step / 2; v += step) ticks.push(Number(v.toPrecision(12)));
  return { min, max, ticks };
}

/** Where a value sits on the scale, in percent from the bottom. */
export function heightPct(value: number, scale: AxisScale): number {
  const span = scale.max - scale.min;
  return span === 0 ? 50 : ((value - scale.min) / span) * 100;
}

/** Where the i-th of n points sits, in percent from the left; one point sits in the middle. */
export function leftPct(index: number, count: number): number {
  return count <= 1 ? 50 : (index / (count - 1)) * 100;
}

/** The point nearest a spot `fraction` of the way across a line of `count` points. */
export function nearestIndex(fraction: number, count: number): number {
  if (count <= 1) return 0;
  return Math.max(0, Math.min(count - 1, Math.round(fraction * (count - 1))));
}

/** The bar under a spot `fraction` of the way across `count` bars. */
export function barIndex(fraction: number, count: number): number {
  return Math.max(0, Math.min(count - 1, Math.floor(fraction * count)));
}

/** What a chart shows, in one sentence for a screen reader and the caption under it. */
export function chartSummary(values: readonly number[], format: (value: number) => string, noun = 'points'): string {
  if (values.length === 0) return `No ${noun}.`;
  const last = values[values.length - 1]!;
  if (values.length === 1) return `1 ${noun.replace(/s$/, '')}: ${format(last)}.`;
  return `${values.length} ${noun}, from ${format(values[0]!)} to ${format(last)}; low ${format(Math.min(...values))}, high ${format(Math.max(...values))}.`;
}

export const plainNumber = (value: number): string => {
  const abs = Math.abs(value);
  if (abs >= 1000) return value.toFixed(0);
  if (abs >= 10) return value.toFixed(abs % 1 === 0 ? 0 : 1);
  return Number(value.toFixed(2)).toString();
};

/** The corners of the line through the values in a 100 by 100 box, y down. */
export function lineCorners(values: readonly number[], scale: AxisScale): [number, number][] {
  return values.map((v, i) => [Number(leftPct(i, values.length).toFixed(2)), Number((100 - heightPct(v, scale)).toFixed(2))]);
}
