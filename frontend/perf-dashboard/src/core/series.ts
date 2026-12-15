import type { Sample, SeriesKey } from "./types";

export const WINDOW = 60;
export const KEYS: SeriesKey[] = ["jsFps", "uiFps", "cpu", "memMb"];
export type Series = Record<SeriesKey, number[]>;

export const emptySeries = (): Series => ({ jsFps: [], uiFps: [], cpu: [], memMb: [] });

export function append(series: Series, samples: Sample[]): Series {
  const next = emptySeries();
  for (const key of KEYS) next[key] = [...series[key], ...samples.map((s) => s[key])].slice(-WINDOW);
  return next;
}

export type Tone = "good" | "warn" | "bad";

export function fpsTone(fps: number): Tone {
  return fps >= 55 ? "good" : fps >= 40 ? "warn" : "bad";
}
