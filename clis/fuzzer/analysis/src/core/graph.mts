import { stableId } from './source.mts';
import type { Interaction, Route } from './map.mts';
import type { Condition } from './source.mts';
import type { StateValue } from './state-effects.mts';

type Scope = { route: string | null; entryMode: string | null; layout?: string };
type State =
  | { kind: 'base' }
  | { kind: 'overlay'; overlay: string; open: boolean }
  | { kind: 'local' | 'zustand' | 'animated'; binding: string; label: string; value: StateValue };
type Node = Scope & { id: string; state: State };
type Edge = {
  action: string;
  from: string;
  to: string | null;
  conditions: Condition[];
  resolution: Interaction['resolution'];
};
export type InteractionGraph = { nodes: Node[]; edges: Edge[] };

const NAVIGATION = new Set(['sidebar-select', 'link', 'push', 'navigate', 'replace', 'back', 'dismiss-to']);

export function buildGraph(routes: Route[], actions: Interaction[]): InteractionGraph {
  const nodes = new Map<string, Node>();
  const edges: Edge[] = [];
  const paths = new Set(routes.map(route => route.route));
  function node(scope: Scope, state: State): string {
    const id = stableId([scope.route, scope.entryMode, scope.layout ?? null, state]);
    if (!nodes.has(id)) nodes.set(id, { ...scope, id, state });
    return id;
  }
  for (const route of routes) node({ route: route.route, entryMode: null }, { kind: 'base' });
  const sidebar = () => node({ route: null, entryMode: 'sidebar' }, { kind: 'overlay', overlay: 'sidebar', open: true });

  for (const action of actions) {
    const scope = {
      route: action.route,
      entryMode: action.route === null ? action.entryMode : null,
      ...(action.layout ? { layout: action.layout } : {}),
    };
    const from = action.entryMode === 'sidebar' || action.entryMode === 'open-drawer'
      ? sidebar() : node(scope, { kind: 'base' });
    let to: string | null = null;
    const path = action.target?.split(/[?#]/, 1)[0].replace(/\/+$/, "") || "/";
    if (action.resolution !== 'unresolved') {
      if (action.stateEffect) {
        const { storage, binding, state, value } = action.stateEffect;
        to = node(scope, { kind: storage, binding, label: state, value });
      } else if (action.target && NAVIGATION.has(action.action) && paths.has(path)) {
        to = node({ route: path, entryMode: null }, { kind: 'base' });
      } else if (action.action === 'drawer-open') {
        to = sidebar();
      } else if (action.action === 'drawer-close' && scope.route !== null) {
        to = node(scope, { kind: 'base' });
      } else if (action.target && ['sheet-open', 'sheet-close'].includes(action.action)) {
        to = node(scope, { kind: 'overlay', overlay: action.target, open: action.action.endsWith('-open') });
      }
    }
    edges.push({ action: action.id, from, to, conditions: action.conditions,
      resolution: to === null ? 'unresolved' : action.resolution });
  }

  return { nodes: [...nodes.values()], edges };
}
