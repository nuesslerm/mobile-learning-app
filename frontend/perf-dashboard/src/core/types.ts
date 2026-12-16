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

export type SeriesKey = "jsFps" | "uiFps" | "cpu" | "memMb" | "commits" | "renderMs" | "msPerCommit";
