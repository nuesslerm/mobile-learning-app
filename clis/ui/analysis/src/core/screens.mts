import { READY } from './scenarios.mts';
import { linksBetween } from './links.mts';
import { stableId } from './source.mts';
import type { InteractionGraph } from './graph.mts';
import type { Link } from './links.mts';
import type { Interaction, InteractionMap, Route } from './map.mts';
import type { RenderBranch, RenderStatus } from './render-states.mts';
import type { Claims, Opening } from './scenarios.mts';
import type { Selector } from './source.mts';

export const SCREENS_SCHEMA = 'ui-screens/1';

/** A route, or a component whose states are all shown elsewhere. */
export type Exclusion = ({ route: string } | { component: string }) & { reason: string };
export type Named = { strategy: Selector['strategy']; value: string };
type Step = { action: string; component: string; event: string | null; selector: Named };
/** How to bring the screen up, or why nothing can yet. */
type Arrival = { opening: Opening & { at: string } } | { opening: null; noFixture: string };
type State = { kind: 'base' } | { kind: RenderStatus; component: string; condition: string; label?: string };
export type Screen = Arrival & {
  rank: number;
  id: string;
  name: string;
  route: string;
  /** Other routes that show the same state. */
  alsoOn: string[];
  state: State;
  /** How many actions of the chart lead here. */
  actions: number;
  /** From the route's own URL; null when only data, a failure or a scenario brings the state up. */
  path: Step[] | null;
  /** Elements that show only here on this route: any one of them says the screen is reached. */
  landmarks: Named[];
};
export type ScreenList = {
  schema: typeof SCREENS_SCHEMA;
  counts: { base: number; states: number; listed: number; noFixture: number };
  screens: Screen[];
  links: Link[];
  excluded: Exclusion[];
};

const byText = (first: string, second: string) => first < second ? -1 : first > second ? 1 : 0;

/** The condition nearest to the element; the ones further out say how the route got there. */
function ownCondition({ conditions }: RenderBranch): string {
  const last = conditions.at(-1);
  return last ? (last.when ? last.expression : `not (${last.expression})`) : '';
}

/** What makes two branches the same state: an error component counts once, any other state once per condition. */
function stateKey(branch: RenderBranch): string {
  const { component, status, source, label } = branch;
  return JSON.stringify(status === 'error' ? [source.path, component, status]
    : [source.path, component, status, label ?? null, ownCondition(branch)]);
}

/** The selectors a caller can use as they are, each once. */
function named(selectors: (Selector | null)[]): Named[] {
  const known = selectors.flatMap(selector => selector?.value ? [{ strategy: selector.strategy, value: selector.value }] : []);
  return [...new Map(known.map(selector => [JSON.stringify(selector), selector])).values()];
}

/** The fewest actions from a route's base view to every state the graph reaches on it. */
function pathsFrom(starts: string[], { edges, renderEdges }: InteractionGraph, actions: ReadonlyMap<string, Interaction>): Map<string, Step[]> {
  const outgoing = Map.groupBy(edges, edge => edge.from);
  const shown = Map.groupBy(renderEdges.filter(edge => edge.triggers.length), edge => edge.from);
  const found = new Map<string, Step[]>(starts.map(start => [start, []]));
  const queue = [...starts];
  for (const node of queue) {
    const path = found.get(node) ?? [];
    const visit = (next: string, steps: Step[]) => {
      if (!found.has(next)) {
        found.set(next, steps);
        queue.push(next);
      }
    };
    for (const { to } of shown.get(node) ?? []) visit(to, path);
    for (const { to, action } of outgoing.get(node) ?? []) {
      const used = actions.get(action);
      const [selector] = used && !used.template ? named([used.selector]) : [];
      if (to && used && selector) {
        visit(to, [...path, { action, component: used.component, event: used.event ?? null, selector }]);
      }
    }
  }
  return found;
}

type Shown = { branch: RenderBranch; triggers: string[]; landmarks: Named[] };

/** Branches of one place under the very same conditions show together; the outermost, which the map reads first, names them. */
function shownTogether(branches: RenderBranch[], triggers: ReadonlyMap<string, InteractionGraph['renderEdges']>): Shown[] {
  const moments = Map.groupBy(branches, ({ route, layout, status, conditions }) => JSON.stringify([route, layout ?? null, status, conditions]));
  return [...moments.values()].map(together => ({ branch: together[0],
    triggers: together.flatMap(({ id }) => (triggers.get(id) ?? []).flatMap(edge => edge.triggers)),
    landmarks: named(together.map(({ selector }) => selector)) }));
}

/** The routes a branch shows on: its own, or every route under its layout. */
function routesOf({ route, layout }: RenderBranch, routes: Route[]): string[] {
  if (route !== null) return routes.filter(known => known.route === route).map(known => known.route);
  const folder = layout?.slice(0, layout.lastIndexOf('/') + 1);
  return folder ? routes.filter(({ source }) => source.startsWith(folder)).map(known => known.route) : [];
}

function nameOf(route: string, state: State): string {
  if (state.kind === 'base') return `${route} · base`;
  const what = state.kind === 'overlay' ? `${state.label ?? state.component} open` : state.label ?? state.kind;
  return `${route} · ${what} · ${state.component}`;
}

type Unranked = Omit<Screen, 'rank' | 'opening' | 'noFixture'>;

const baseNodes = ({ nodes }: InteractionGraph, route: string | null, layout?: string): string[] =>
  nodes.filter(node => node.route === route && node.layout === layout && node.state.kind === 'base').map(node => node.id);

function baseScreens(routes: Route[], graph: InteractionGraph, interactions: Interaction[]): Unranked[] {
  const state: State = { kind: 'base' };
  return routes.map(({ route }) => {
    const nodes = new Set(baseNodes(graph, route));
    return { id: stableId([route, 'base']), name: nameOf(route, state), route, alsoOn: [], state,
      actions: graph.edges.filter(edge => edge.to && nodes.has(edge.to)).length, path: [],
      landmarks: named(interactions.filter(action => action.route === route && !action.template && !action.conditions.length)
        .map(({ selector }) => selector)).filter(({ strategy }) => strategy === 'id') };
  });
}

/** The way to a branch from the base view of the place it shows on. */
function wayTo(graph: InteractionGraph, interactions: Interaction[]): (branch: RenderBranch) => Step[] | null {
  const actions = new Map(interactions.map(action => [action.id, action]));
  const renderNodes = Map.groupBy(graph.nodes, node => node.state.kind === 'render' ? node.state.branch : '');
  const known = new Map<string, Map<string, Step[]>>();
  return ({ id, route, layout }) => {
    const place = JSON.stringify([route, layout]);
    const paths = known.get(place) ?? pathsFrom(baseNodes(graph, route, layout), graph, actions);
    known.set(place, paths);
    return renderNodes.get(id)?.map(node => paths.get(node.id)).find(path => path) ?? null;
  };
}

/** One state, on the route that reaches it in the fewest actions. */
function stateScreen(key: string, moments: Shown[], routes: Route[], pathTo: ReturnType<typeof wayTo>): Unranked[] {
  const own = moments.filter(({ branch }) => branch.route !== null);
  const places = (own.length ? own : moments)
    .flatMap(moment => routesOf(moment.branch, routes).map(route => ({ ...moment, route, path: pathTo(moment.branch) })))
    .sort((first, second) => (first.path?.length ?? Infinity) - (second.path?.length ?? Infinity) || byText(first.route, second.route));
  if (!places.length) return [];
  const [{ route, branch, path }] = places;
  const here = places.filter(place => place.route === route);
  const state: State = { kind: branch.status, component: branch.component, condition: ownCondition(branch),
    ...(branch.label ? { label: branch.label } : {}) };
  return [{
    id: stableId([route, key]), name: nameOf(route, state), route,
    alsoOn: [...new Set(places.map(place => place.route))].filter(name => name !== route).sort(byText), state,
    actions: new Set(here.flatMap(place => place.triggers)).size, path,
    landmarks: named(here.flatMap(place => place.landmarks)),
  }];
}

/** The condition joins the name where two states would otherwise share one. */
function distinctNames(screens: Unranked[]): Unranked[] {
  const named = Map.groupBy(screens, screen => screen.name);
  return screens.map(screen => screen.state.kind !== 'base' && (named.get(screen.name)?.length ?? 0) > 1
    ? { ...screen, name: `${screen.name} (${screen.state.condition})` } : screen);
}

/** A scenario that provides the state says how to open it; any other state opens from its route's base view. */
function arrival({ name, route, path }: Unranked, claims: Claims): Arrival {
  const base = claims.get(nameOf(route, { kind: 'base' }));
  const claimed = claims.get(name);
  const at = claimed?.at ?? base?.at ?? route;
  if (at.includes('[')) return { opening: null, noFixture: `No scenario gives an address for ${route}` };
  if (claimed) return { opening: { ...claimed, at } };
  if (!path) return { opening: null, noFixture: 'No action leads here, and no scenario provides it' };
  const untappable = path.find(({ event }) => event !== null && event !== 'onPress');
  if (untappable) return { opening: null, noFixture: `${untappable.selector.value} needs ${untappable.event}, which a tap does not do` };
  return { opening: { scenario: base?.scenario ?? READY, at, tap: [...base?.tap ?? [], ...path.map(({ selector }) => selector)] } };
}

export function listScreens(mapping: InteractionMap, excluded: Exclusion[], claims: Claims, states?: number): ScreenList {
  const { graph, interactions, renderBranches = [] } = mapping;
  if (!graph) throw new Error('The interaction map has no graph');
  const leftOut = new Set(excluded.map(entry => 'route' in entry ? entry.route : entry.component));
  const inApp = new Set([...mapping.routes.map(({ route }) => route), ...renderBranches.map(({ component }) => component)]);
  const unknown = [...leftOut].filter(name => !inApp.has(name));
  if (unknown.length) throw new Error(`Excluded, but not in the app: ${unknown.join(', ')}`);

  const routes = mapping.routes.filter(({ route }) => !leftOut.has(route)).sort((first, second) => byText(first.route, second.route));
  const base = baseScreens(routes, graph, interactions);
  const shown = shownTogether(renderBranches, Map.groupBy(graph.renderEdges, edge => edge.branch))
    .filter(({ branch }) => !leftOut.has(branch.component));
  const pathTo = wayTo(graph, interactions);
  const other = distinctNames([...Map.groupBy(shown, ({ branch }) => stateKey(branch))]
    .flatMap(([key, moments]) => stateScreen(key, moments, routes, pathTo)))
    .sort((first, second) => second.actions - first.actions || second.alsoOn.length - first.alsoOn.length ||
      byText(first.name, second.name) || byText(first.id, second.id));
  const names = new Set([...base, ...other].map(({ name }) => name));
  const rotten = [...claims].filter(([name]) => !names.has(name)).map(([name, { scenario }]) => `${name} (${scenario})`);
  if (rotten.length) throw new Error(`Scenarios provide states that the app does not have: ${rotten.join(', ')}`);
  const shownOn = Map.groupBy([...base, ...other].flatMap(({ id, route, landmarks }) => landmarks.map(landmark => ({ id, place: JSON.stringify([route, landmark]) }))),
    ({ place }) => place);
  const screens = [...base, ...other.slice(0, states)].map((screen, index) => ({ rank: index + 1, ...screen, ...arrival(screen, claims),
    landmarks: screen.landmarks.filter(landmark => shownOn.get(JSON.stringify([screen.route, landmark]))?.length === 1) }));
  return { schema: SCREENS_SCHEMA, counts: { base: base.length, states: other.length, listed: screens.length,
    noFixture: screens.filter(({ opening }) => !opening).length }, screens, links: linksBetween(screens, graph, interactions), excluded };
}
