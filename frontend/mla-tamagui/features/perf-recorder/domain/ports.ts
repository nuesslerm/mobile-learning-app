import type { FunctionTime, MetricReading, RenderTotals, Sample } from './sample';

export interface MetricSource {
  read(): MetricReading;
}

/** Render work since the previous `drain`. */
export interface RenderTally {
  drain(): RenderTotals;
}

/** Where the JS thread spent its time since the previous `drain`, by function. */
export interface FunctionSampler {
  drain(): Promise<FunctionTime[]>;
}

export interface SampleSink {
  send(samples: Sample[]): Promise<void>;
}

export interface Clock {
  now(): number;
}

export interface Scheduler {
  every(ms: number, run: () => void): () => void;
}
