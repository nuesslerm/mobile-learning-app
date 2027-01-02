import type { InteractionGraph } from './graph.mts';
import type { Interaction } from './map.mts';
import type { Named, Screen } from './screens.mts';

/** How one listed screen leads to another. */
export type Link = {
  from: string;
  to: string;
  /** The control's words, its test id, or the component that holds it. */
  label: string;
  /** The element to press; null when the source does not name it, or when a scenario or an address brings the screen up. */
  selector: Named | null;
  /** The handler that leads on, `onBack` for a way back; null when a scenario or an address brings the screen up. */
  event: string | null;
};
type Opened = Screen & { opening: NonNullable<Screen['opening']> };

const distinct = (links: Link[]): Link[] => [...new Map(links.map(link => [JSON.stringify(link), link])).values()];

/** The actions that open another route, from base view to base view. */
function routeLinks(base: ReadonlyMap<string, Screen>, { nodes, edges }: InteractionGraph, interactions: Interaction[]): Link[] {
  const routes = new Map(nodes.map(({ id, route }) => [id, route]));
  const actions = new Map(interactions.map(action => [action.id, action]));
  const screenOf = (node: string | null) => base.get(routes.get(node ?? '') ?? '');
  return edges.flatMap(edge => {
    const [from, to, action] = [screenOf(edge.from), screenOf(edge.to), actions.get(edge.action)];
    if (!from || !to || from === to || !action) return [];
    const selector = action.selector?.value && !action.template ? { strategy: action.selector.strategy, value: action.selector.value } : null;
    return [{ from: from.id, to: to.id, label: action.label ?? selector?.value ?? action.component, selector, event: action.event ?? null }];
  });
}

/** Of two addresses that fit a path, the one with fewer parameters is the route. */
function routeAt(address: string, routes: string[]): string | undefined {
  const parts = address.replace(/\?.*$/, '').split('/');
  const parameters = (route: string) => route.split('/').filter(part => part.startsWith('[')).length;
  return routes.filter(route => {
    const wanted = route.split('/');
    return wanted.length === parts.length && wanted.every((part, index) => part.startsWith('[') || part === parts[index]);
  }).sort((first, second) => parameters(first) - parameters(second))[0];
}

/** To a screen that taps, a scenario or an address of its own bring up: from the screen that the same address shows after the most of the same taps, or else from that address's base view. */
function stateLinks(screens: Screen[], base: ReadonlyMap<string, Screen>): Link[] {
  const opened = screens.filter((screen): screen is Opened => screen.opening !== null);
  const startsWith = (taps: Named[], start: Named[]) => start.every(({ value }, index) => taps[index]?.value === value);
  return opened.filter(({ state, opening }) => state.kind !== 'base' || opening.tap.length).flatMap(({ id, route, opening }) => {
    const { at, scenario, tap } = opening;
    const [before] = opened.filter(other => other.id !== id && other.opening.at === at && other.opening.scenario === scenario &&
      other.opening.tap.length < tap.length && startsWith(tap, other.opening.tap))
      .sort((first, second) => second.opening.tap.length - first.opening.tap.length);
    const from = before ?? base.get(routeAt(at, [...base.keys()]) ?? route);
    if (!from?.opening || from.id === id) return [];
    const rest = tap.slice(before ? before.opening.tap.length : 0);
    const under = scenario !== from.opening.scenario ? [scenario] : at !== from.opening.at ? [at] : [];
    return [{ from: from.id, to: id, label: [...under, ...rest.map(({ value }) => value)].join(' → ') || 'as it opens',
      selector: under.length ? null : rest[0] ?? null, event: under.length || !rest.length ? null : 'onPress' }];
  });
}

export function linksBetween(screens: Screen[], graph: InteractionGraph, interactions: Interaction[]): Link[] {
  const base = new Map(screens.filter(({ state }) => state.kind === 'base').map(screen => [screen.route, screen]));
  return distinct([...routeLinks(base, graph, interactions), ...stateLinks(screens, base)]);
}
