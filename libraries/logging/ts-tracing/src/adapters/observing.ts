import type { FinishedSpan } from '../core/types';
import type { SpanExporter } from '../ports/SpanExporter';

/** Tells `observe` about every span before passing it on: how the app lets a screen see its own data calls end. */
export function observing(inner: SpanExporter, observe: (span: FinishedSpan) => void): SpanExporter {
  return {
    export(spans) {
      for (const span of spans) observe(span);
      inner.export(spans);
    },
    flush: () => inner.flush?.() ?? Promise.resolve(),
  };
}
