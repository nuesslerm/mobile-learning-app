import type { Sample, SeriesKey } from "./types";

export const WINDOW = 60;
export const KEYS: SeriesKey[] = ["jsFps", "uiFps", "cpu", "memMb", "commits", "renderMs", "msPerCommit"];
export type Series = Record<SeriesKey, number[]>;

export const emptySeries = (): Series => ({ jsFps: [], uiFps: [], cpu: [], memMb: [], commits: [], renderMs: [], msPerCommit: [] });

const read = (s: Sample, key: SeriesKey): number => (key === "msPerCommit" ? (s.commits > 0 ? s.renderMs / s.commits : 0) : s[key]);

export function append(series: Series, samples: Sample[]): Series {
  const next = emptySeries();
  for (const key of KEYS) next[key] = [...series[key], ...samples.map((s) => read(s, key))].slice(-WINDOW);
  return next;
}

/** A lane with only zeros has no source behind it (UI fps without the native toolkit). */
export const hasData = (values: number[]): boolean => values.some((v) => v > 0);

export type Tone = "good" | "warn" | "bad";

export function fpsTone(fps: number): Tone {
  return fps >= 55 ? "good" : fps >= 40 ? "warn" : "bad";
}
