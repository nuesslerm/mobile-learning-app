import type { FinishedSpan } from '../core/types';

/** Where finished spans go. `export` never throws and never waits for the network. */
export type SpanExporter = {
  export(spans: FinishedSpan[]): void;
  flush?(): Promise<void>;
};
