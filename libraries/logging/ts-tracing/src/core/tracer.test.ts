import { describe, expect, it } from 'vitest';
import { memoryExporter } from '../adapters/memoryExporter';
import { startHttpClientSpan } from './httpSpan';
import { createTracer, toUnixNano } from './tracer';

function harness() {
  const exporter = memoryExporter();
  let ms = 1_700_000_000_000;
  let counter = 0;
  const errors: unknown[] = [];
  const tracer = createTracer({
    exporter,
    nowMs: () => (ms += 5),
    randomHex: (bytes) => String(++counter).padStart(bytes * 2, '0'),
    onExportError: (e) => errors.push(e),
  });
  return { tracer, exporter, errors };
}

describe('tracer', () => {
  it('given a span started inside trace(), when it ends, then it is a child of that trace span in the same trace', async () => {
    const { tracer, exporter } = harness();

    await tracer.trace('db.writing.get', { kind: 'client' }, async (outer) => {
      tracer.startSpan('http.client GET /x', { kind: 'client' }).end();
      expect(tracer.active()?.spanId).toBe(outer.spanId);
      expect(outer.traceId).toHaveLength(32);
    });

    const [child, outer] = exporter.spans;
    expect(child!.parentSpanId).toBe(outer!.spanId);
    expect(child!.traceId).toBe(outer!.traceId);
    expect(outer!.kind).toBe('client');
  });

  it('given an async function that rejects, when traced, then the span ends as an error and the rejection still reaches the caller', async () => {
    const { tracer, exporter } = harness();

    await expect(tracer.trace('db.x.get', {}, () => Promise.reject(new Error('boom')))).rejects.toThrow('boom');

    expect(exporter.spans.map((s) => [s.name, s.error])).toEqual([['db.x.get', true]]);
  });

  it('given a span that is ended twice, when exported, then it is exported once and carries the attributes set before the end', () => {
    const { tracer, exporter } = harness();
    const span = tracer.startSpan('ui.fcp', { attributes: { screen: 'home' } });
    span.setAttribute('route', '/');

    span.end();
    span.end({ error: true });

    expect(exporter.spans).toHaveLength(1);
    expect(exporter.spans[0]).toMatchObject({ attributes: { screen: 'home', route: '/' }, error: false });
  });

  it('given a span, when its traceparent is read, then it names that span', () => {
    const { tracer } = harness();
    const span = tracer.startSpan('x');
    expect(span.traceparent()).toBe(`00-${span.traceId}-${span.spanId}-01`);
  });

  it('given a throwing exporter, when a span ends, then the error goes to onExportError and not to the caller', () => {
    const errors: unknown[] = [];
    const tracer = createTracer({ exporter: { export: () => { throw new Error('sink down'); } }, nowMs: () => 1, randomHex: (b) => '1'.repeat(b * 2), onExportError: (e) => errors.push(e) });

    tracer.startSpan('x').end();

    expect(errors).toHaveLength(1);
  });

  it('given a span that is still open, when work runs within it, then spans of that work are its children and it stays open', () => {
    const { tracer, exporter } = harness();
    const span = tracer.startSpan('app.LendBook');

    const answer = tracer.within(span, () => {
      tracer.startSpan('db.shelf.find').end();
      return 7;
    });
    tracer.startSpan('ui.fcp').end();

    expect([answer, tracer.active()]).toEqual([7, undefined]);
    expect(exporter.spans.map((s) => [s.name, s.parentSpanId])).toEqual([['db.shelf.find', span.spanId], ['ui.fcp', undefined]]);
  });

  it('given fractional milliseconds, when converted, then the nanosecond string keeps the fraction without BigInt', () => {
    expect(toUnixNano(1700000000123.5)).toBe('1700000000123500000');
    expect(toUnixNano(1700000000123)).toBe('1700000000123000000');
  });

  it('given a request sent without fetch, when its span is finished with a status or none, then a 2xx is ok and a 5xx or no response is an error', () => {
    const { tracer, exporter } = harness();

    startHttpClientSpan('post', 'https://h/v1/audio/12345', tracer).finish(200);
    startHttpClientSpan('post', 'https://h/v1/audio/12345', tracer).finish(503);
    startHttpClientSpan('post', 'https://h/v1/audio/12345', tracer).finish(undefined);

    expect(exporter.spans.map((s) => [s.name, s.error, s.attributes['http.response.status_code']])).toEqual([
      ['http.client POST /v1/audio/{id}', false, 200],
      ['http.client POST /v1/audio/{id}', true, 503],
      ['http.client POST /v1/audio/{id}', true, undefined],
    ]);
  });
});
