import { describe, expect, it } from 'vitest';
import { batching } from './batching';
import { chain } from './chain';
import { logExporter } from './logExporter';
import { memoryExporter } from './memoryExporter';
import { otlpBody, otlpHttpExporter } from './otlp';
import type { FinishedSpan } from '../core/types';

const span = (name: string, extra: Partial<FinishedSpan> = {}): FinishedSpan => ({
  traceId: 'a'.repeat(32), spanId: 'b'.repeat(16), name, kind: 'client',
  startUnixNano: '1700000000000000000', endUnixNano: '1700000000012000000', attributes: { screen: 'home', retries: 2, ok: true }, error: false, ...extra,
});

describe('exporters', () => {
  it('given a client span with attributes, when encoded as OTLP, then the wire body has its kind, typed attributes and an error status only when it failed', () => {
    const body = otlpBody([span('a'), span('b', { error: true, parentSpanId: 'c'.repeat(16) })], { 'service.name': 'mla-tamagui' }) as {
      resourceSpans: { resource: { attributes: unknown[] }; scopeSpans: { spans: Record<string, unknown>[] }[] }[];
    };

    const [first, second] = body.resourceSpans[0]!.scopeSpans[0]!.spans;
    expect(first).toMatchObject({ kind: 3, attributes: [
      { key: 'screen', value: { stringValue: 'home' } }, { key: 'retries', value: { intValue: '2' } }, { key: 'ok', value: { boolValue: true } },
    ] });
    expect(first).not.toHaveProperty('status');
    expect(second).toMatchObject({ parentSpanId: 'c'.repeat(16), status: { code: 2 } });
    expect(body.resourceSpans[0]!.resource.attributes).toEqual([{ key: 'service.name', value: { stringValue: 'mla-tamagui' } }]);
  });

  it('given an OTLP exporter whose receiver is down, when a batch is exported, then the failure goes to onError and the call does not throw', async () => {
    const errors: unknown[] = [];
    const posted: string[] = [];
    const down = otlpHttpExporter({ endpoint: 'http://h:1/', resource: {}, post: async (url) => { posted.push(url); throw new Error('refused'); }, onError: (e) => errors.push(e) });

    down.export([span('a')]);
    await Promise.resolve();
    await Promise.resolve();

    expect(posted).toEqual(['http://h:1/v1/traces']);
    expect(errors).toHaveLength(1);
  });

  it('given a failing exporter first in a chain, when spans are exported, then the next exporter still gets them and the error is reported', () => {
    const kept = memoryExporter();
    const errors: unknown[] = [];

    chain([{ export: () => { throw new Error('x'); } }, kept], (e) => errors.push(e)).export([span('a')]);

    expect(kept.spans).toHaveLength(1);
    expect(errors).toHaveLength(1);
  });

  it('given a batching exporter, when spans arrive below the size, then they are sent together after the delay or at once at the size', () => {
    const sent: number[] = [];
    let run: (() => void) | undefined;
    const exporter = batching({ export: (b) => void sent.push(b.length) }, { maxBatch: 3, flushAfterMs: 1000, setTimer: (fn) => { run = fn; return 1; }, clearTimer: () => { run = undefined; } });

    exporter.export([span('a')]);
    exporter.export([span('b')]);
    expect(sent).toEqual([]);
    run?.();
    exporter.export([span('c'), span('d'), span('e')]);

    expect(sent).toEqual([2, 3]);
  });

  it('given spans, when exported as log events, then each is one span event with its ids, duration and attributes', () => {
    const events: [string, Record<string, unknown>][] = [];

    logExporter((event, fields) => void events.push([event, fields])).export([span('db.writing.get')]);

    expect(events).toEqual([['span', expect.objectContaining({ name: 'db.writing.get', durationMs: 12, screen: 'home', error: false })]]);
  });
});
