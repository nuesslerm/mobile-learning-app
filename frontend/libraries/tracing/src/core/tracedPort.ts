import { ATTR, dbSpan } from './contract';
import { tracer as sharedTracer } from './registry';
import type { Tracer } from './types';

const TRACED = Symbol.for('mla.tracedPort');

/** Whether `port` came from `tracedPort`: how a test of a composition root checks that no data port was bound bare. */
export function isTraced(port: unknown): boolean {
  return (typeof port === 'object' || typeof port === 'function') && port !== null && (port as Record<symbol, unknown>)[TRACED] === true;
}

/**
 * A data-layer port whose every method call is a `db.<store>.<method>` client span. Wrap an adapter where its feature's composition root
 * binds it, so the port itself and the domain that calls it stay free of tracing. A method that throws or rejects ends its span as an
 * error; the result and the error reach the caller unchanged.
 */
const proxies = new WeakMap<object, Map<string, { tracer: Tracer; proxy: object }>>();

export function tracedPort<T extends object>(port: T, store: string, tracer: Tracer = sharedTracer): T {
  // The same port wrapped again is the same object: state kept per port (a WeakMap, a store keyed by it) must see one port, not one per container.
  const known = proxies.get(port)?.get(store);
  if (known?.tracer === tracer) return known.proxy as T;
  // One wrapper per method, so `port.subscribe` is the same function on every read: React compares it between renders.
  const wrappers = new Map<string, { original: unknown; wrapper: (...args: unknown[]) => unknown }>();
  const proxy = new Proxy(port, {
    get(target, property, receiver) {
      if (property === TRACED) return true;
      const value: unknown = Reflect.get(target, property, receiver);
      if (typeof value !== 'function' || typeof property !== 'string') return value;
      const cached = wrappers.get(property);
      if (cached?.original === value) return cached.wrapper;
      const wrapper = (...args: unknown[]) =>
        tracer.trace(
          dbSpan(store, property),
          { kind: 'client', attributes: { [ATTR.dbStore]: store, [ATTR.dbOperation]: property } },
          () => value.apply(target, args) as unknown
        );
      wrappers.set(property, { original: value, wrapper });
      return wrapper;
    },
  });
  const byStore = proxies.get(port) ?? new Map<string, { tracer: Tracer; proxy: object }>();
  byStore.set(store, { tracer, proxy });
  proxies.set(port, byStore);
  return proxy;
}
