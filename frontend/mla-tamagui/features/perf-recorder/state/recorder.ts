import { Logger } from '@lib/logging';
import type { Clock, FunctionSampler, MetricSource, RenderTally, SampleSink, Scheduler } from '../domain/ports';
import type { Sample } from '../domain/sample';

export interface RecorderDeps {
  metrics: MetricSource;
  renders: RenderTally;
  functions: FunctionSampler;
  sink: SampleSink;
  clock: Clock;
  scheduler: Scheduler;
  intervalMs?: number;
}

const ONE_SECOND = 1000;

/** Once per interval: read the metrics, drain the render tally and the function sampler, and send one sample. */
export function createRecorder(deps: RecorderDeps) {
  let stopTicking: (() => void) | null = null;
  let busy = false;

  async function tick(): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      const sample: Sample = { t: deps.clock.now(), ...deps.metrics.read(), ...deps.renders.drain(), top: await deps.functions.drain() };
      await deps.sink.send([sample]);
    } catch (error) {
      Logger.warn('perf_recorder.tick_failed', { message: error instanceof Error ? error.message : String(error) });
    } finally {
      busy = false;
    }
  }

  return {
    tick,
    start() {
      stopTicking ??= deps.scheduler.every(deps.intervalMs ?? ONE_SECOND, () => void tick());
    },
    stop() {
      stopTicking?.();
      stopTicking = null;
    },
  };
}
