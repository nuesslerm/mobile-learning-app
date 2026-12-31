import type { MetricReading, RenderTotals, Sample, TraceEvent } from './sample';

export interface MetricSource {
  read(): MetricReading;
}

/** Render work since the previous `drain`. */
export interface RenderTally {
  drain(): RenderTotals;
}

/** Trace events since the previous `drain`. */
export interface EventTally {
  drain(): TraceEvent[];
}

export interface SampleSink {
  send(samples: Sample[]): Promise<void>;
}

export interface Clock {
  now(): number;
}

export type RecorderPorts = {
  metrics: MetricSource;
  renders: RenderTally;
  events: EventTally;
  sink: SampleSink;
  clock: Clock;
};
