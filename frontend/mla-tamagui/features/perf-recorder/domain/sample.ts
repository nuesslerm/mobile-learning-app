/** One second of the app's perf; the wire format `wf perf stream` accepts. It adds what the app cannot see (CPU, memory, per-function time) from outside. */
export interface Sample {
  t: number;
  jsFps: number;
  uiFps: number;
  cpu: number;
  memMb: number;
  commits: number;
  renders: number;
  renderMs: number;
  events: TraceEvent[];
}

/** A finished span of the app (an HTTP call, a screen's load), placed on the samples' time axis. */
export interface TraceEvent {
  t: number;
  durationMs: number;
  name: string;
  error: boolean;
}

export interface MetricReading {
  jsFps: number;
  uiFps: number;
  cpu: number;
  memMb: number;
}

export interface RenderTotals {
  commits: number;
  renders: number;
  renderMs: number;
}
