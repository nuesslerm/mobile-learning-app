import { describe, expect, it } from 'vitest';
import { memoryExporter } from '../adapters/memoryExporter';
import { startScreenTrace } from './screenTrace';
import { createTracer } from './tracer';

function setup() {
  const exporter = memoryExporter();
  let now = 1_700_000_000_000;
  const tracer = createTracer({ exporter, nowMs: () => now, randomHex: (b) => 'a'.repeat(b * 2), onExportError: () => undefined });
  let pendingRun: (() => void) | undefined;
  const deps = {
    tracer, nowMs: () => now, settleMs: 1000, attributes: () => ({ 'app.version': '1.2.3', 'update.group': 'g1' }),
    setTimer: (run: () => void) => { pendingRun = run; return 1; },
    clearTimer: () => { pendingRun = undefined; },
  };
  return { exporter, deps, advance: (ms: number) => { now += ms; }, settle: () => pendingRun?.() };
}

describe('screen trace', () => {
  it('given a screen that commits at 40, 300 and 900 ms, when it goes quiet, then FCP is 40 ms and LCP is 900 ms, both tagged with the screen', () => {
    const { exporter, deps, advance, settle } = setup();
    const trace = startScreenTrace(deps, 'leetcode/[id]/problem');

    advance(40); trace.commit();
    advance(260); trace.commit();
    advance(600); trace.commit();
    expect(exporter.spans.map((s) => s.name)).toEqual(['ui.fcp']);
    settle();

    const [fcp, lcp] = exporter.spans;
    const ms = (s: typeof fcp) => (Number(s!.endUnixNano.slice(0, -6)) - Number(s!.startUnixNano.slice(0, -6)));
    expect([fcp!.name, ms(fcp), lcp!.name, ms(lcp)]).toEqual(['ui.fcp', 40, 'ui.lcp', 900]);
    expect(lcp!.attributes).toEqual({ 'app.version': '1.2.3', 'update.group': 'g1', screen: 'leetcode/[id]/problem', route: 'leetcode/[id]/problem' });
  });

  it('given a screen that leaves before it settles, when it unmounts, then its LCP is exported once at the last commit', () => {
    const { exporter, deps, advance } = setup();
    const trace = startScreenTrace(deps, 'home');

    advance(50); trace.commit();
    advance(70); trace.commit();
    trace.unmount();
    trace.unmount();

    expect(exporter.spans.map((s) => s.name)).toEqual(['ui.fcp', 'ui.lcp']);
  });

  it('given a screen that never commits, when it unmounts, then nothing is exported', () => {
    const { exporter, deps } = setup();
    startScreenTrace(deps, 'home').unmount();
    expect(exporter.spans).toEqual([]);
  });
});
