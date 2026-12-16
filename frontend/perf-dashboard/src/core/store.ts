import { Logger } from "@lib/logging";
import { follow, type Follower } from "./follow";
import type { PerfFeed } from "./ports";
import { WINDOW, append, emptySeries, type Series } from "./series";
import { merge } from "./trace";
import { placeTops } from "./tops";
import type { FunctionTime, Sample, Summary, TraceEvent } from "./types";

export interface View {
  series: Series;
  summary: Summary | null;
  live: boolean;
  times: number[];
  /** The function self times of each second in the window, aligned with `times`. */
  tops: FunctionTime[][];
  events: TraceEvent[];
  /** Index into the series arrays under the pointer or of the selected event. */
  cursor: number | null;
  selected: TraceEvent | null;
}

const SUMMARY_EVERY_MS = 1000;

/** The dashboard's state as an external store: it follows the feed while something is subscribed and stops when nothing is. */
export function createStore(feed: PerfFeed) {
  let view: View = { series: emptySeries(), summary: null, live: false, times: [], tops: [], events: [], cursor: null, selected: null };
  const listeners = new Set<() => void>();
  let follower: Follower | null = null;
  let timer: ReturnType<typeof setInterval> | null = null;

  const absorb = (batch: Sample[]): Partial<View> => {
    let times = view.times;
    let tops = view.tops;
    for (const sample of batch) {
      times = [...times, sample.t].slice(-WINDOW);
      tops = [...tops, []].slice(-WINDOW);
      tops = placeTops(times, tops, sample);
    }
    return { series: append(view.series, batch), times, tops, events: merge(view.events, batch.flatMap((x) => x.events ?? [])) };
  };

  const set = (patch: Partial<View>) => {
    view = { ...view, ...patch };
    listeners.forEach((listener) => listener());
  };

  const start = () => {
    follower = follow(feed, (batch) => set(absorb(batch)), (live) => view.live !== live && set({ live }));
    timer = setInterval(() => {
      feed.summary().then(
        (summary) => set({ summary }),
        (error: unknown) => Logger.warn("perf_dashboard.summary_failed", { message: error instanceof Error ? error.message : String(error) }),
      );
    }, SUMMARY_EVERY_MS);
  };

  const stop = () => {
    follower?.stop();
    if (timer) clearInterval(timer);
    follower = null;
    timer = null;
  };

  return {
    subscribe(listener: () => void) {
      listeners.add(listener);
      if (listeners.size === 1) start();
      return () => {
        listeners.delete(listener);
        if (listeners.size === 0) stop();
      };
    },
    snapshot: () => view,
    hover: (cursor: number | null) => view.cursor !== cursor && set({ cursor }),
    select: (selected: TraceEvent | null, cursor: number | null) => set({ selected, cursor }),
    async clear() {
      await feed.clear();
      set({ series: emptySeries(), summary: null, times: [], tops: [], events: [], cursor: null, selected: null });
      follower?.restart();
    },
  };
}

export type DashboardStore = ReturnType<typeof createStore>;
