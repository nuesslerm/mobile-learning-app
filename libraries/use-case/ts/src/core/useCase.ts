import { appSpan, ATTR, tracer, type Span } from '@lib/tracing';

declare const answer: unique symbol;

/** A request to one use case. `kind` is the use case's name in the trace; `Output` is what it answers, a promise when it has to wait. */
export type Message<Kind extends string = string, Output = unknown> = { readonly kind: Kind; readonly [answer]?: [Output] };
export type AnswerOf<M> = M extends { readonly [answer]?: [infer Output] } ? Output : never;

/** The use case of one message. Only the function `bindUseCases` returns calls it. */
export type Handler<M extends Message, Ports = unknown> = (message: M, ports: Ports) => AnswerOf<M>;

// oxlint-disable-next-line typescript/no-explicit-any -- a handler is contravariant in both, so no narrower type holds every handler
type AnyHandler = (message: any, ports: any) => unknown;
type MessageOf<H> = H extends (message: infer M, ports: never) => unknown ? M : never;
type Everything<Union> = (Union extends unknown ? (one: Union) => void : never) extends (all: infer All) => void ? All : never;
type PortsOf<H> = Everything<H extends (message: never, ports: infer Ports) => unknown ? Ports : never>;
/** `Handlers` when each handler is listed under the kind of its message. */
type Listed<Handlers> = { [Kind in keyof Handlers]: MessageOf<Handlers[Kind]> extends { readonly kind: Kind } ? Handlers[Kind] : never };

/** The one way into a feature's use cases: runs the use case of a message in its span. */
export type UseCases<Handlers> = <Kind extends keyof Handlers>(message: { readonly kind: Kind } & MessageOf<Handlers[Kind]>) => AnswerOf<MessageOf<Handlers[Kind]>>;

const isObject = (value: unknown): value is object => typeof value === 'object' && value !== null;
const isPromise = (value: unknown): value is Promise<unknown> => isObject(value) && typeof (value as { then?: unknown }).then === 'function';
const isAbort = (cause: unknown): boolean => isObject(cause) && (cause as { name?: unknown }).name === 'AbortError';

/** `target` with every method run as a child of `span`: after its first `await` a handler has no active span of its own. */
function inside<T extends object>(target: T, span: Span, deep: boolean): T {
  return new Proxy(target, {
    get(_, name) {
      const value: unknown = Reflect.get(target, name);
      if (typeof value === 'function') return (...args: unknown[]) => tracer.within(span, () => Reflect.apply(value, target, args) as unknown);
      return deep && isObject(value) ? inside(value, span, false) : value;
    },
  });
}

/**
 * Binds a feature's handlers to its ports. Each run is a span `app.<kind>` whose outcome is `ok`, `error`, or `cancelled` when it was aborted;
 * what the handler asks of its ports is below that span. Answers and errors reach the caller unchanged.
 */
export function bindUseCases<Handlers extends Record<string, AnyHandler>>(handlers: Handlers & Listed<Handlers>, ports: PortsOf<Handlers[keyof Handlers]>): UseCases<Handlers> {
  return ((message: Message) => {
    const span = tracer.startSpan(appSpan(message.kind), { attributes: { [ATTR.useCase]: message.kind } });
    const told = (outcome: 'ok' | 'error' | 'cancelled') => {
      span.setAttribute(ATTR.outcome, outcome);
      span.end({ error: outcome === 'error' });
    };
    const failed = (cause: unknown): never => {
      told(isAbort(cause) ? 'cancelled' : 'error');
      throw cause;
    };
    let given: unknown;
    try {
      given = tracer.within(span, () => handlers[message.kind]!(message, inside(ports as object, span, true)));
    } catch (cause) {
      return failed(cause);
    }
    if (isPromise(given)) {
      return given.then((value) => {
        told('ok');
        return value;
      }, failed);
    }
    told('ok');
    return given;
  }) as UseCases<Handlers>;
}
