export type SpanKind = 'internal' | 'client' | 'server';
export type AttributeValue = string | number | boolean;
export type Attributes = Record<string, AttributeValue>;

/** What a span looks like once it has ended: the unit an exporter receives. */
export type FinishedSpan = {
  traceId: string;
  spanId: string;
  parentSpanId?: string;
  name: string;
  kind: SpanKind;
  startUnixNano: string;
  endUnixNano: string;
  attributes: Attributes;
  error: boolean;
};

export type SpanContext = { traceId: string; spanId: string };

export type Span = SpanContext & {
  setAttribute(key: string, value: AttributeValue): void;
  /** Ends the span once; later calls do nothing. */
  end(options?: { error?: boolean; endMs?: number }): void;
  /** The W3C `traceparent` of this span, for an outgoing request. */
  traceparent(): string;
};

export type StartOptions = { kind?: SpanKind; attributes?: Attributes; parent?: SpanContext; /** When the span began, in milliseconds since the Unix epoch, for an interval measured elsewhere. */ startMs?: number };

export type Tracer = {
  startSpan(name: string, options?: StartOptions): Span;
  /** Runs `fn` with a span that is the default parent of spans started meanwhile; ends it when `fn` returns or settles, as an error if it throws. */
  trace<T>(name: string, options: StartOptions, fn: (span: Span) => T): T;
  /** Runs `fn` with `span` as the default parent of spans started meanwhile, and leaves the span open. */
  within<T>(span: Span, fn: () => T): T;
  active(): Span | undefined;
};
