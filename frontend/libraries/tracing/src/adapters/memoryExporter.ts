import type { FinishedSpan } from '../core/types';
import type { SpanExporter } from '../ports/SpanExporter';

/** Keeps spans in memory: the exporter of tests. */
export function memoryExporter(): SpanExporter & { spans: FinishedSpan[] } {
  const spans: FinishedSpan[] = [];
  return { spans, export: (batch) => void spans.push(...batch) };
}

export const noopExporter: SpanExporter = { export: () => undefined };
