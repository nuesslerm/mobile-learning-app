import { describe, expect, it } from 'vitest';
import { createRouteEvents } from '../routeEvents';

describe('route events', () => {
  it('given a route change when drained then one ui.route marker names where it went from and to', () => {
    const routes = createRouteEvents(() => 5000);
    routes.record('/leetcode/library', '/');
    expect(routes.drain()).toEqual([{ t: 5000, durationMs: 1, name: 'ui.route / → /leetcode/library', error: false }]);
  });

  it('given drained events when drained again then there are none', () => {
    const routes = createRouteEvents();
    routes.record('/a');
    routes.drain();
    expect(routes.drain()).toEqual([]);
  });
});
