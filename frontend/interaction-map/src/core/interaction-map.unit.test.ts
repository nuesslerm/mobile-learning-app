import { describe, expect, it } from 'vitest';
import { actionName, outcome, readMap } from './interaction-map';

const node = (id: string, route: string | null, state = { kind: 'base' } as object) => ({ id, route, state });
const interaction = (id: string, fields: object = {}) => ({
  id, route: '/tamil', component: 'Card', action: 'press', selector: { strategy: 'id', value: 'open-review' },
  source: { path: 'app/tamil.tsx', line: 3, column: 1 }, target: null, conditions: [], resolution: 'resolved', ...fields,
});
const map = (fields: object = {}) => ({
  schema: 'fuzzer-interaction-map/1',
  routes: [{ route: '/tamil', source: 'app/tamil.tsx', dynamic: false }, { route: '/', source: 'app/index.tsx', dynamic: false }],
  interactions: [interaction('open')],
  graph: { nodes: [node('tamil', '/tamil'), node('home', '/')], edges: [{ action: 'open', from: 'tamil', to: 'home', resolution: 'resolved' }] },
  ...fields,
});

describe('reading the interaction map', () => {
  it('given an action between two screens, when the map is read, then its screen lists it by name with where it leads', () => {
    const read = readMap(map());

    const [open] = read.byRoute.get('/tamil')!.actions;
    expect([actionName(open), outcome(open)]).toEqual(['Open review', '/']);
    expect(read.routes.map((route) => route.path)).toEqual(['/', '/tamil']);
  });

  it('given an action whose screen is missing, when the map is read, then it is refused', () => {
    const broken = map({ graph: { nodes: [node('home', '/')], edges: [{ action: 'open', from: 'tamil', to: 'home', resolution: 'resolved' }] } });

    expect(() => readMap(broken)).toThrow('missing or duplicate link');
  });

  it('given a file of another schema, when it is read, then it is refused', () => {
    expect(() => readMap({ schema: 'other/1' })).toThrow('valid interaction graph');
  });
});
