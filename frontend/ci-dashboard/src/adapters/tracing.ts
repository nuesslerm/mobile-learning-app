import { configureTracer, createTracer } from "@lib/tracing";

type UserTiming = Pick<Performance, "timeOrigin" | "now" | "measure" | "clearMeasures" | "mark" | "clearMarks">;
const traceSlots = 64;

export function installDashboardTracing(timing: UserTiming = performance) {
  let slot = 0;
  configureTracer(createTracer({
    nowMs: () => timing.timeOrigin + timing.now(),
    randomHex: (bytes) => Array.from(crypto.getRandomValues(new Uint8Array(bytes)), (byte) => byte.toString(16).padStart(2, "0")).join(""),
    exporter: {
      export(spans) {
        for (const span of spans) {
          if (span.kind !== "client") continue;
          const entry = `ci-dashboard.http.${slot}`;
          slot = (slot + 1) % traceSlots;
          const start = Math.max(0, Number(span.startUnixNano) / 1e6 - timing.timeOrigin);
          const end = Math.max(start, Number(span.endUnixNano) / 1e6 - timing.timeOrigin);
          const status = span.attributes["http.response.status_code"];
          const outcome = span.error || (typeof status === "number" && (status < 200 || status >= 300)) ? "error" : "ok";
          timing.clearMeasures(entry);
          timing.measure(entry, { start, end, detail: { name: span.name, traceId: span.traceId, spanId: span.spanId, status, outcome } });
        }
      },
    },
    onExportError: () => {
      timing.clearMarks("ci-dashboard.trace.export_failed");
      timing.mark("ci-dashboard.trace.export_failed");
    },
  }));
}
