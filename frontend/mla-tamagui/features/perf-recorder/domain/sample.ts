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
