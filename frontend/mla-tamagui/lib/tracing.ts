// The app's one tracer. Import after ./logger in app/_layout.tsx. Spans go to the app log pipeline (and with it Better Stack) and,
// when EXPO_PUBLIC_TRACE_LOOPBACK_URL names the OTLP receiver of `wf --performance`, to its local SQLite database as well.
import { Logger } from '@lib/logging';
import { batching, chain, configureTracer, createTracer, durationMs, filtering, logExporter, observing, otlpHttpExporter, settleActiveScreens, tracer, type FinishedSpan, type SpanExporter } from '@lib/tracing';
import { configureScreenTrace } from '@lib/app-platform';
import Constants from 'expo-constants';
import { AppState } from 'react-native';
import * as Updates from 'expo-updates';

// A static reference, so Expo inlines it into the bundle; a dynamic read finds nothing on a device.
const loopbackUrl = process.env.EXPO_PUBLIC_TRACE_LOOPBACK_URL;

const reportFailure = (error: unknown) => {
  Logger.withError(error).warn('tracing.export.failed');
};

// The log pipeline has an ingest quota, and every data call is a span: it gets the screen timings, the failures and the slow calls, while the local receiver gets all.
const SLOW_MS = 100;
const exporters: SpanExporter[] = [
  filtering(
    logExporter((event, fields) => Logger.info(event, fields)),
    (span) => span.error || span.name.startsWith('ui.') || durationMs(span) >= SLOW_MS
  ),
];
if (loopbackUrl) {
  exporters.push(
    otlpHttpExporter({
      endpoint: loopbackUrl,
      resource: { 'service.name': 'mla-tamagui', 'app.version': Constants.expoConfig?.version ?? 'unknown', platform: process.env.EXPO_OS ?? 'unknown' },
      // keepalive lets the last batch of a closing page finish
      post: (url, body) => fetch(url, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body, keepalive: true }),
      onError: reportFailure,
    })
  );
}

const nowMs = () => (typeof performance !== 'undefined' && typeof performance.timeOrigin === 'number' ? performance.timeOrigin + performance.now() : Date.now());

// Screens listen here for the end of their own data calls.
const spanEndListeners = new Set<(span: FinishedSpan) => void>();

/** Every span that ends, for a listener outside the tracer (the perf recorder). */
export function onSpanEnd(listener: (span: FinishedSpan) => void): () => void {
  spanEndListeners.add(listener);
  return () => void spanEndListeners.delete(listener);
}

const sink = observing(batching(chain(exporters, reportFailure), { maxBatch: 50, flushAfterMs: 2000, setTimer: (run, ms) => setTimeout(run, ms), clearTimer: (timer) => clearTimeout(timer as ReturnType<typeof setTimeout>) }), (span) => {
  for (const listener of spanEndListeners) listener(span);
});

configureTracer(createTracer({
  exporter: sink,
  nowMs,
  randomHex: (bytes) => Array.from({ length: bytes }, () => Math.floor(Math.random() * 256).toString(16).padStart(2, '0')).join(''),
  onExportError: reportFailure,
}));

// Spans wait up to two seconds to travel in one batch; a page that closes or an app that goes to the background sends them first.
const flush = () => {
  settleActiveScreens();
  void sink.flush?.();
};
AppState.addEventListener('change', (state) => {
  if (state !== 'active') flush();
});
if (typeof document !== 'undefined') {
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') flush();
  });
  window.addEventListener('pagehide', flush);
}

const manifest = Updates.manifest;
const metadata = manifest && 'metadata' in manifest ? manifest.metadata : undefined;
const updateGroup = metadata && 'updateGroup' in metadata && typeof metadata.updateGroup === 'string' ? metadata.updateGroup : 'embedded';

// A screen is settled when it has gone a second without a React commit.
configureScreenTrace({
  tracer,
  nowMs,
  setTimer: (run, ms) => setTimeout(run, ms),
  clearTimer: (timer) => clearTimeout(timer as ReturnType<typeof setTimeout>),
  settleMs: 1000,
  attributes: () => ({ 'app.version': Constants.expoConfig?.version ?? 'unknown', 'update.group': updateGroup }),
  onSpanEnd: (listener) => {
    spanEndListeners.add(listener);
    return () => void spanEndListeners.delete(listener);
  },
});
