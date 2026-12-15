import { Logger } from "@lib/logging";
import { follow, type Follower } from "./follow";
import type { PerfFeed } from "./ports";
import { append, emptySeries, type Series } from "./series";
import type { Summary } from "./types";

export interface View {
  series: Series;
  summary: Summary | null;
  live: boolean;
}

const SUMMARY_EVERY_MS = 1000;

/** The dashboard's state as an external store: it follows the feed while something is subscribed and stops when nothing is. */
export function createStore(feed: PerfFeed) {
  let view: View = { series: emptySeries(), summary: null, live: false };
  const listeners = new Set<() => void>();
  let follower: Follower | null = null;
  let timer: ReturnType<typeof setInterval> | null = null;

  const set = (patch: Partial<View>) => {
    view = { ...view, ...patch };
    listeners.forEach((listener) => listener());
  };

  const start = () => {
    follower = follow(feed, (batch) => set({ series: append(view.series, batch) }), (live) => view.live !== live && set({ live }));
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
    async clear() {
      await feed.clear();
      set({ series: emptySeries(), summary: null });
      follower?.restart();
    },
  };
}

export type DashboardStore = ReturnType<typeof createStore>;
