import { ATTR, configureTracer, createTracer, memoryExporter, type FinishedSpan } from '@lib/tracing';

export type UseCaseTrace = {
  /** Every span that ended, oldest first. */
  spans: FinishedSpan[];
  /** The outcomes of each use case that ran, by its name, in the order of the names. */
  answered(): Record<string, string[]>;
};

/** Makes the shared tracer record into memory, so a test reads which use cases ran. */
export function traceUseCases(): UseCaseTrace {
  const exporter = memoryExporter();
  let ids = 0;
  let ms = 0;
  configureTracer(
    createTracer({
      exporter,
      nowMs: () => ++ms,
      randomHex: (bytes) => (++ids).toString(16).padStart(bytes * 2, '0'),
      onExportError: (error) => {
        throw error;
      },
    })
  );
  return {
    spans: exporter.spans,
    answered() {
      const all: Record<string, string[]> = {};
      for (const { attributes } of exporter.spans) {
        const name = attributes[ATTR.useCase];
        if (typeof name === 'string') (all[name] ??= []).push(String(attributes[ATTR.outcome]));
      }
      return Object.fromEntries(Object.entries(all).sort(([a], [b]) => (a < b ? -1 : 1)));
    },
  };
}
