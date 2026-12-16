export interface FunctionTime {
  name: string;
  selfMs: number;
}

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
  /** When the profiling window behind `top` began (Unix ms). */
  topFrom?: number;
  events: TraceEvent[];
}

/** A finished span of the app on the samples' time axis. */
export interface TraceEvent {
  t: number;
  durationMs: number;
  name: string;
  error: boolean;
}

export interface Stat {
  avg: number;
  min: number;
  p95: number;
  max: number;
  jank: number;
}

export interface Summary {
  samples: number;
  jsFps: Stat;
  uiFps: Stat;
  cpu: Stat;
  memMb: Stat;
  commits: number;
  renders: number;
  renderMs: number;
  top: FunctionTime[];
}

export type SeriesKey = "jsFps" | "uiFps" | "cpu" | "memMb" | "commits" | "msPerCommit";
