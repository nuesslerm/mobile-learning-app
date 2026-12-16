import { Logger } from '@lib/logging';
import { onSpanEnd } from '@/lib/tracing';
import { createCommitTally } from '../data/commitTally';
import { createHttpSink } from '../data/httpSink';
import { combineEvents } from '../data/combineEvents';
import { createFrameStalls } from '../data/frameStalls';
import { createSpanEvents } from '../data/spanEvents';
import { createToolkitMetrics } from '../data/toolkitMetrics';
import { createRecorder } from '../state/recorder';

let started = false;

/** The composition root: wires the adapters to the recorder and starts it when EXPO_PUBLIC_PERF_STREAM_URL is set. */
export function startPerfRecorder(): void {
  const url = process.env.EXPO_PUBLIC_PERF_STREAM_URL;
  if (started || !url) return;
  started = true;
  const commits = createCommitTally();
  const recorder = createRecorder({
    metrics: createToolkitMetrics(),
    renders: commits,
    events: combineEvents(
      createSpanEvents(onSpanEnd, (span) => span.attributes['http.route'] === '/samples' || Object.values(span.attributes).some((value) => typeof value === 'string' && value.startsWith(url))),
      commits.events,
      createFrameStalls(),
    ),
    sink: createHttpSink(url),
    clock: { now: Date.now },
    scheduler: { every: (ms, run) => { const id = setInterval(run, ms); return () => clearInterval(id); } },
  });
  recorder.start();
  Logger.info('perf_recorder.started', { url });
}
