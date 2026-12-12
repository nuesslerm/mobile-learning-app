import { describe, expect, it } from 'vitest';
import { memoryExporter } from '../adapters/memoryExporter';
import { configureTracer, tracer } from './registry';
import { createTracer } from './tracer';

describe('the shared tracer', () => {
  it('given no host configuration, when work is traced, then it runs and nothing is recorded', () => {
    expect(tracer.trace('db.x.get', {}, () => 41 + 1)).toBe(42);
    expect(tracer.active()).toBeUndefined();
  });

  it('given a host that configures a tracer, when a feature starts a span through the shared tracer, then the host exporter receives it', () => {
    const exporter = memoryExporter();
    configureTracer(createTracer({ exporter, nowMs: () => 1, randomHex: (b) => 'a'.repeat(b * 2), onExportError: () => undefined }));

    tracer.startSpan('ui.fcp').end();

    expect(exporter.spans.map((s) => s.name)).toEqual(['ui.fcp']);
  });
});
