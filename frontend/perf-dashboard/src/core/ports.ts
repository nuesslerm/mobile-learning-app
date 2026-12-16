import type { Sample, Summary } from "./types";

/** What the dashboard needs from the perf server. */
export interface PerfFeed {
  /** Samples at or after `from`; resolves as soon as one exists, or empty after the server's wait. */
  poll(from: number, signal: AbortSignal): Promise<Sample[]>;
  summary(): Promise<Summary>;
  clear(): Promise<void>;
  exportUrl: string;
}
