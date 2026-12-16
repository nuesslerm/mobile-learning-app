import { tracedFetchInternal } from "@lib/tracing";
import type { PerfFeed } from "../core/ports";
import type { Sample, Summary } from "../core/types";

async function json<T>(url: string, init?: RequestInit): Promise<T> {
  const response = await tracedFetchInternal(url, init);
  if (!response.ok) throw new Error(`${url} answered ${response.status}`);
  return (await response.json()) as T;
}

export function httpFeed(base = ""): PerfFeed {
  return {
    exportUrl: `${base}/export.json`,
    poll: (from, signal) => json<Sample[]>(`${base}/poll?from=${from}`, { signal }),
    summary: () => json<Summary>(`${base}/summary.json`),
    clear: async () => {
      await tracedFetchInternal(`${base}/clear`, { method: "POST" });
    },
  };
}
