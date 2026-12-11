import type { SpanExporter } from '../ports/SpanExporter';

/** One exporter for several: every one gets every batch, and one that throws never stops the others. */
export function chain(exporters: SpanExporter[], onError: (error: unknown) => void): SpanExporter {
  return {
    export(spans) {
      for (const exporter of exporters) {
        try {
          exporter.export(spans);
        // oxlint-disable-next-line mobile-learn/no-unhandled-catch -- this library sits below the logger; the failure goes to the host's onError
        } catch (error) {
          onError(error);
        }
      }
    },
    async flush() {
      await Promise.all(exporters.map(async (exporter) => {
        try {
          await exporter.flush?.();
        // oxlint-disable-next-line mobile-learn/no-unhandled-catch -- as above
        } catch (error) {
          onError(error);
        }
      }));
    },
  };
}
