import { describe, expect, it } from 'vitest';
import { memoryExporter } from '../adapters/memoryExporter';
import { settleActiveScreens, startScreenTrace } from './screenTrace';
import { createTracer } from './tracer';
import type { FinishedSpan } from './types';

function setup() {
  const exporter = memoryExporter();
  let now = 1_700_000_000_000;
  const tracer = createTracer({ exporter, nowMs: () => now, randomHex: (b) => 'a'.repeat(b * 2), onExportError: () => undefined });
  let pendingRun: (() => void) | undefined;
  const listeners = new Set<(span: FinishedSpan) => void>();
  const deps = {
    tracer, nowMs: () => now, settleMs: 1000, attributes: () => ({ 'app.version': '1.2.3', 'update.group': 'g1' }),
    setTimer: (run: () => void) => { pendingRun = run; return 1; },
    clearTimer: () => { pendingRun = undefined; },
    onSpanEnd: (listener: (span: FinishedSpan) => void) => { listeners.add(listener); return () => void listeners.delete(listener); },
  };
  const dataCallEndingAt = (endMs: number, name = 'db.library_content.problem') => {
    for (const listener of listeners) listener({ traceId: 'a'.repeat(32), spanId: 'b'.repeat(16), name, kind: 'client', startUnixNano: '1', endUnixNano: `${endMs}000000`, attributes: {}, error: false });
  };
  return { exporter, deps, advance: (ms: number) => { now += ms; }, now: () => now, settle: () => pendingRun?.(), dataCallEndingAt, listeners };
}

const ms = (s: { startUnixNano: string; endUnixNano: string }) => Number(s.endUnixNano.slice(0, -6)) - Number(s.startUnixNano.slice(0, -6));

describe('screen trace', () => {
  it('given a screen whose data calls end at 300 and 900 ms, when it goes quiet, then FCP is 40 ms and LCP is 900 ms, both tagged with the screen', () => {
    const { exporter, deps, advance, now, settle, dataCallEndingAt } = setup();
    const begun = now();
    const trace = startScreenTrace(deps, 'leetcode/[id]/problem');

    advance(40); trace.mounted();
    dataCallEndingAt(begun + 300);
    dataCallEndingAt(begun + 900, 'http.client GET /v1/problems/{id}');
    expect(exporter.spans.map((s) => s.name)).toEqual(['ui.fcp']);
    settle();

    const [fcp, lcp] = exporter.spans;
    expect([fcp!.name, ms(fcp!), lcp!.name, ms(lcp!)]).toEqual(['ui.fcp', 40, 'ui.lcp', 900]);
    expect(lcp!.attributes).toEqual({ 'app.version': '1.2.3', 'update.group': 'g1', screen: 'leetcode/[id]/problem', route: 'leetcode/[id]/problem' });
  });

  it('given a quiet timer that runs late, when a data call ends after the quiet spell, then LCP stays at the last call before it', () => {
    const { exporter, deps, advance, now, settle, dataCallEndingAt } = setup();
    const begun = now();
    const trace = startScreenTrace(deps, 'leetcode/[id]');

    advance(30); trace.mounted();
    dataCallEndingAt(begun + 900);
    dataCallEndingAt(begun + 3200, 'db.symbol_bar.setItem');
    settle();

    expect(exporter.spans.map((s) => [s.name, ms(s)])).toEqual([['ui.fcp', 30], ['ui.lcp', 900]]);
  });

  it('given a screen with no data calls, when it settles, then LCP equals FCP', () => {
    const { exporter, deps, advance, settle } = setup();
    const trace = startScreenTrace(deps, 'settings');

    advance(25); trace.mounted();
    settle();

    expect(exporter.spans.map((s) => [s.name, ms(s)])).toEqual([['ui.fcp', 25], ['ui.lcp', 25]]);
  });

  it('given spans that are not data calls, when they end, then they do not move LCP', () => {
    const { exporter, deps, advance, now, settle, dataCallEndingAt } = setup();
    const begun = now();
    const trace = startScreenTrace(deps, 'home');

    advance(30); trace.mounted();
    dataCallEndingAt(begun + 5000, 'ui.fcp');
    settle();

    expect(ms(exporter.spans[1]!)).toBe(30);
  });

  it('given a screen that leaves before it settles, when it unmounts twice, then its LCP is exported once and listening stops', () => {
    const { exporter, deps, advance, listeners } = setup();
    const trace = startScreenTrace(deps, 'home');

    advance(50); trace.mounted();
    trace.unmount();
    trace.unmount();

    expect(exporter.spans.map((s) => s.name)).toEqual(['ui.fcp', 'ui.lcp']);
    expect(listeners.size).toBe(0);
  });

  it('given a screen that never mounts, when it unmounts, then nothing is exported', () => {
    const { exporter, deps } = setup();
    startScreenTrace(deps, 'home').unmount();
    expect(exporter.spans).toEqual([]);
  });

  it('given screens that are up when the page closes, when the active screens are settled, then each exports its LCP at its last data call', () => {
    const { exporter, deps, advance, now, dataCallEndingAt } = setup();
    const begun = now();
    const trace = startScreenTrace(deps, 'home');

    advance(30); trace.mounted();
    dataCallEndingAt(begun + 400);
    settleActiveScreens();
    settleActiveScreens();

    expect(exporter.spans.map((s) => [s.name, ms(s)])).toEqual([['ui.fcp', 30], ['ui.lcp', 400]]);
    trace.unmount();
  });
});
