import { configureScreenTrace } from '@lib/app-platform';
import { screen, waitFor } from '@lib/flow-test-harness';
import { configureTracer, createTracer, memoryExporter, tracer, type FinishedSpan } from '@lib/tracing';
import { afterEach, describe, expect, it } from 'vitest';

import { app } from '../../app';
import { pace } from '@lib/waits';

describe('screen timing', () => {
  afterEach(() => configureScreenTrace(undefined));

  it('given a configured tracer, when the app renders the settings screen, then it records ui.fcp and ui.lcp for that screen with the app attributes', async () => {
    const exporter = memoryExporter();
    const listeners = new Set<(span: FinishedSpan) => void>();
    configureTracer(createTracer({ exporter, nowMs: () => performance.timeOrigin + performance.now(), randomHex: (b) => 'a'.repeat(b * 2), onExportError: () => undefined }));
    configureScreenTrace({
      tracer,
      nowMs: () => performance.timeOrigin + performance.now(),
      setTimer: (run, ms) => {
        const timer = { cancelled: false };
        void pace('the screen settles', ms).then(() => (timer.cancelled ? undefined : run()));
        return timer;
      },
      clearTimer: (timer) => {
        (timer as { cancelled: boolean }).cancelled = true;
      },
      settleMs: 60,
      attributes: () => ({ 'app.version': '9.9.9', 'update.group': 'flow' }),
      onSpanEnd: (listener: (span: FinishedSpan) => void) => {
        listeners.add(listener);
        return () => void listeners.delete(listener);
      },
    });

    await app.render('/settings');
    expect(screen.getByTestId('SettingsIndexScreen')).toBeTruthy();
    await waitFor(() => expect(exporter.spans.map((span) => span.name)).toContain('ui.lcp'));

    const screens = exporter.spans.filter((span) => span.attributes.screen === 'shell/settings/index');
    expect(screens.map((span) => span.name)).toEqual(['ui.fcp', 'ui.lcp']);
    expect(screens[0]!.attributes).toMatchObject({ 'app.version': '9.9.9', 'update.group': 'flow', route: 'shell/settings/index' });
  });
});
