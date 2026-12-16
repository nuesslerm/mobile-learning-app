import { WINDOW } from "./series";
import type { FunctionTime, Sample } from "./types";

const SLOT_MS = 1000;

/**
 * A profiling window can span several seconds. Place its functions on every second it covered, each at its share, so the JS Top track has no gaps
 * between windows. `times` and `tops` already hold the sample's own second.
 */
export function placeTops(times: number[], tops: FunctionTime[][], sample: Sample): FunctionTime[][] {
  if (sample.top.length === 0 || !sample.topFrom) return tops;
  const covered: number[] = [];
  times.forEach((t, i) => {
    if (t > sample.topFrom! && t - SLOT_MS < sample.t) covered.push(i);
  });
  if (covered.length === 0) return tops;
  const share = sample.top.map((f) => ({ name: f.name, selfMs: f.selfMs / covered.length }));
  const next = [...tops];
  for (const i of covered) next[i] = share;
  return next.slice(-WINDOW);
}
