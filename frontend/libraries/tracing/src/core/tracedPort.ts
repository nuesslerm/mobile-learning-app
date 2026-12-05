import { ATTR, dbSpan } from './contract';
import { tracer as sharedTracer } from './registry';
import type { Tracer } from './types';

/**
 * A data-layer port whose every method call is a `db.<store>.<method>` client span. Wrap an adapter where its feature's composition root
 * binds it, so the port itself and the domain that calls it stay free of tracing. A method that throws or rejects ends its span as an
 * error; the result and the error reach the caller unchanged.
 */
export function tracedPort<T extends object>(port: T, store: string, tracer: Tracer = sharedTracer): T {
  return new Proxy(port, {
    get(target, property, receiver) {
      const value: unknown = Reflect.get(target, property, receiver);
      if (typeof value !== 'function' || typeof property !== 'string') return value;
      return (...args: unknown[]) =>
        tracer.trace(
          dbSpan(store, property),
          { kind: 'client', attributes: { [ATTR.dbStore]: store, [ATTR.dbOperation]: property } },
          () => value.apply(target, args) as unknown
        );
    },
  });
}
