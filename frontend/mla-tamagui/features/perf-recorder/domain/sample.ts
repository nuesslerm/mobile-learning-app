export interface FunctionTime {
  name: string;
  selfMs: number;
}

/** One second of the app's perf; the wire format `wf perf stream` accepts. */
export interface Sample {
  t: number;
  jsFps: number;
  uiFps: number;
  cpu: number;
  memMb: number;
  commits: number;
  renders: number;
  renderMs: number;
  top: FunctionTime[];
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
