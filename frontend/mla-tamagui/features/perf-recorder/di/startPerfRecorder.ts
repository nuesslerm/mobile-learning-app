import { Logger } from '@lib/logging';
import { bindUseCases } from '@lib/use-case';
import { createCommitTally } from '../data/commitTally';
import { combineEvents } from '../data/combineEvents';
import { createFrameStalls } from '../data/frameStalls';
import { createHttpSink } from '../data/httpSink';
import { repeat } from '../data/repeat';
import { createRouteEvents } from '../data/routeEvents';
import { createSpanEvents, type EndedSpan } from '../data/spanEvents';
import { createToolkitMetrics } from '../data/toolkitMetrics';
import { recordSampleHandler } from '../state/recordSample';

const ONE_SECOND = 1000;

let started = false;
const routes = createRouteEvents();

/** Called on every route change; the marker rides the next sample once the recorder runs. */
export function recordRoute(to: string, from?: string): void {
  if (started) routes.record(to, from);
}

/** The composition root: binds the recorder to its adapters and runs it once a second when EXPO_PUBLIC_PERF_STREAM_URL is set; the shell hands in where finished spans come from. */
export function startPerfRecorder(onSpanEnd: (listener: (span: EndedSpan) => void) => () => void): void {
  const url = process.env.EXPO_PUBLIC_PERF_STREAM_URL;
  if (started || !url) return;
  started = true;
  const commits = createCommitTally();
  const isOwnTraffic = ({ attributes }: EndedSpan) =>
    attributes['app.use_case'] === 'RecordSample' || attributes['http.route'] === '/samples' || Object.values(attributes).some((value) => typeof value === 'string' && value.startsWith(url));
  const run = bindUseCases({ RecordSample: recordSampleHandler }, {
    metrics: createToolkitMetrics(),
    renders: commits,
    events: combineEvents(createSpanEvents(onSpanEnd, isOwnTraffic), commits.events, routes, createFrameStalls()),
    sink: createHttpSink(url),
    clock: { now: Date.now },
  });
  repeat(() => run({ kind: 'RecordSample' }), ONE_SECOND);
  Logger.info('perf_recorder.started', { url });
}
