import { describe, expect, it } from 'vitest';
import { memoryExporter } from '../adapters/memoryExporter';
import { isTraced, tracedPort } from './tracedPort';
import { createTracer } from './tracer';

function setup() {
  const exporter = memoryExporter();
  const tracer = createTracer({ exporter, nowMs: () => 1, randomHex: (b) => 'e'.repeat(b * 2), onExportError: () => undefined });
  return { exporter, tracer };
}

class Drafts {
  private rows = new Map<string, string>([['a', 'x']]);
  readonly name = 'drafts';
  read(key: string) { return this.rows.get(key); }
  async write(key: string, value: string) { this.rows.set(key, value); }
  async fail(): Promise<never> { throw new Error('disk full'); }
}

describe('tracedPort', () => {
  it('given a class-based port, when a sync and an async method are called, then each is a db span named store and method and the results are unchanged', async () => {
    const { exporter, tracer } = setup();
    const drafts = tracedPort(new Drafts(), 'code_drafts', tracer);

    expect(drafts.read('a')).toBe('x');
    await drafts.write('b', 'y');

    expect(drafts.name).toBe('drafts');
    expect(exporter.spans.map((s) => [s.name, s.kind, s.attributes['db.store'], s.attributes['db.operation']])).toEqual([
      ['db.code_drafts.read', 'client', 'code_drafts', 'read'],
      ['db.code_drafts.write', 'client', 'code_drafts', 'write'],
    ]);
  });

  it('given a method that rejects, when called through the port, then its span is an error and the caller still gets the rejection', async () => {
    const { exporter, tracer } = setup();

    await expect(tracedPort(new Drafts(), 'code_drafts', tracer).fail()).rejects.toThrow('disk full');

    expect(exporter.spans.map((s) => [s.name, s.error])).toEqual([['db.code_drafts.fail', true]]);
  });

  it('given a bare port and a traced one, when asked, then only the traced one says so', () => {
    const { tracer } = setup();
    expect([isTraced(new Drafts()), isTraced(tracedPort(new Drafts(), 'd', tracer)), isTraced(undefined), isTraced(() => 1)]).toEqual([false, true, false, false]);
  });

  it('given a traced port, when a method is read twice, then it is the same function, so React sees a stable subscribe', () => {
    const { tracer } = setup();
    const drafts = tracedPort(new Drafts(), 'd', tracer);
    expect(drafts.read).toBe(drafts.read);
  });

  it('given one port wrapped twice for the same store, when compared, then both are the same object', () => {
    const { tracer } = setup();
    const drafts = new Drafts();
    expect(tracedPort(drafts, 'd', tracer)).toBe(tracedPort(drafts, 'd', tracer));
    expect(tracedPort(drafts, 'other', tracer)).not.toBe(tracedPort(drafts, 'd', tracer));
  });
});
