import { Logger } from '@lib/logging';
import { createCommitTally } from '../data/commitTally';
import { createHttpSink } from '../data/httpSink';
import { combineEvents } from '../data/combineEvents';
import { createFrameStalls } from '../data/frameStalls';
import { createRouteEvents } from '../data/routeEvents';
import { createSpanEvents, type EndedSpan } from '../data/spanEvents';
import { createToolkitMetrics } from '../data/toolkitMetrics';
import { createRecorder } from '../state/recorder';

let started = false;
const routes = createRouteEvents();

/** Called on every route change; the marker rides the next sample once the recorder runs. */
export function recordRoute(to: string, from?: string): void {
  if (started) routes.record(to, from);
}

/** The composition root: wires the adapters to the recorder and starts it when EXPO_PUBLIC_PERF_STREAM_URL is set; the shell hands in where finished spans come from. */
export function startPerfRecorder(onSpanEnd: (listener: (span: EndedSpan) => void) => () => void): void {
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
      routes,
      createFrameStalls(),
    ),
    sink: createHttpSink(url),
    clock: { now: Date.now },
    scheduler: { every: (ms, run) => { const id = setInterval(run, ms); return () => clearInterval(id); } },
  });
  recorder.start();
  Logger.info('perf_recorder.started', { url });
}
