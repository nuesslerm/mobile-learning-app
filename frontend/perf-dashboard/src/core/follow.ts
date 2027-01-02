import { retry } from "@lib/waits";
import { Logger } from "@lib/logging";
import type { PerfFeed } from "./ports";
import type { Sample } from "./types";

const RETRY_MS = 1000;

export interface Follower {
  stop(): void;
  /** Start again from the first sample, after the server was cleared. */
  restart(): void;
}

/** Long-polls the feed and hands each batch to `onBatch`, the moment the server has one. */
export function follow(feed: PerfFeed, onBatch: (samples: Sample[]) => void, onStatus: (live: boolean) => void): Follower {
  let from = 0;
  let generation = 0;
  let abort = new AbortController();

  const loop = async (mine: number) => {
    while (mine === generation) {
      try {
        const batch = await retry("performance feed", { firstMs: RETRY_MS, longestMs: RETRY_MS, attempts: Number.MAX_SAFE_INTEGER }, async () => {
          if (mine !== generation) return [];
          try {
            return await feed.poll(from, abort.signal);
          } catch (error) {
            if (mine !== generation) return [];
            onStatus(false);
            Logger.warn("perf_dashboard.poll_failed", { message: error instanceof Error ? error.message : String(error) });
            throw error;
          }
        });
        if (mine !== generation) return;
        onStatus(true);
        from += batch.length;
        if (batch.length > 0) onBatch(batch);
      } catch (error) {
        if (mine !== generation) return;
        Logger.warn("perf_dashboard.poll_failed", { message: error instanceof Error ? error.message : String(error) });
        onStatus(false);
        return;
      }
    }
  };

  const begin = () => {
    generation += 1;
    abort = new AbortController();
    void loop(generation);
  };
  begin();
  return {
    stop() {
      generation += 1;
      abort.abort();
    },
    restart() {
      abort.abort();
      from = 0;
      begin();
    },
  };
}
