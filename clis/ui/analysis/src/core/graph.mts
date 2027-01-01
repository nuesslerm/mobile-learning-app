import { stableId } from './source.mts';
import type { Interaction, Route } from './map.mts';
import type { Condition } from './source.mts';
import type { StateValue } from './state-effects.mts';
import type { BoundRenderMatch, RenderBranch, RenderStatus } from './render-states.mts';

type Scope = { route: string | null; entryMode: string | null; layout?: string };
type State =
  | { kind: 'base' }
  | { kind: 'external'; host: string; label: string }
  | { kind: 'overlay'; overlay: string; open: boolean }
  | { kind: 'render'; branch: string; status: RenderStatus }
  | { kind: 'query'; action: string; label: string }
  | { kind: 'editor-history'; action: 'undo' | 'redo'; label: string }
  | { kind: 'clipboard'; action: 'read' | 'write'; label: string }
  | { kind: 'editor-insert'; label: string }
  | { kind: 'keyboard-dismiss'; surface: 'native' | 'editor'; label: string }
  | { kind: 'share-request'; label: string }
  | { kind: 'route-params'; label: string }
  | { kind: 'browser-request' | 'terminal-request'; action: string; label: string }
  | { kind: 'sheet-dismiss'; label: string }
  | { kind: 'abort-request'; label: string }
  | { kind: 'history'; action: 'back' | 'drawer-close'; label: string }
  | { kind: 'local' | 'zustand' | 'animated' | 'ref'; binding: string; label: string; value: StateValue };
type Node = Scope & { id: string; state: State };
type Edge = {
  action: string;
  from: string;
  to: string | null;
  conditions: Condition[];
  resolution: Interaction['resolution'];
};
type RenderEdge = { from: string; to: string; branch: string; triggers: string[] };
export type InteractionGraph = { nodes: Node[]; edges: Edge[]; renderEdges: RenderEdge[] };

const NAVIGATION = new Set(['sidebar-select', 'link', 'push', 'navigate', 'replace', 'back', 'dismiss-to']);

function templateMatch(paths: Set<string>, segments: (string | null)[]): string | null {
  const matches = [...paths].filter(path => {
    const parts = path.slice(1).split('/');
    return parts.length === segments.length && segments.every((segment, index) =>
      segment === null ? /^\[[^.[\]]+\]$/.test(parts[index]) : segment === parts[index]);
  });
  return matches.length === 1 ? matches[0] : null;
}

/** The state an action asks for on the screen it is on, in the order one action's effects take precedence. */
function requestedState(action: Interaction): State | undefined {
  if (action.stateEffect) {
    const { storage, binding, state, value } = action.stateEffect;
    return { kind: storage, binding, label: state, value };
  }
  if (action.queryRefetch) return { kind: 'query', action: action.id, label: 'Query refresh requested' };
  if (action.editorHistory) {
    const { operation } = action.editorHistory;
    return { kind: 'editor-history', action: operation, label: operation === 'undo' ? 'Undo requested' : 'Redo requested' };
  }
  if (action.clipboardEffect) {
    const { operation } = action.clipboardEffect;
    return { kind: 'clipboard', action: operation,
      label: operation === 'read' ? 'Clipboard read requested' : 'Clipboard write requested' };
  }
  if (action.editorInsert) return { kind: 'editor-insert', label: 'Insert text at the editor selection' };
  if (action.keyboardDismiss) {
    const { surface } = action.keyboardDismiss;
    return { kind: 'keyboard-dismiss', surface,
      label: surface === 'editor' ? 'Editor blur requested' : 'Native keyboard dismissal requested' };
  }
  if (action.shareRequest) return { kind: 'share-request', label: 'Native share sheet requested' };
  if (action.routeParams) return { kind: 'route-params', label: 'Route parameters updated' };
  if (action.browserRequest) {
    const { operation } = action.browserRequest;
    return { kind: 'browser-request', action: operation, label: `Browser ${operation} requested` };
  }
  if (action.terminalRequest) {
    const { operation } = action.terminalRequest;
    return { kind: 'terminal-request', action: operation, label: `Terminal ${operation} requested` };
  }
  if (action.sheetDismiss) return { kind: 'sheet-dismiss', label: 'Bottom sheet dismissal requested' };
  return action.abortRequest ? { kind: 'abort-request', label: 'Abort signal requested' } : undefined;
}

type Outcome = { scope?: Scope; state: State; resolution?: Interaction['resolution'] };
const SIDEBAR: Outcome = { scope: { route: null, entryMode: 'sidebar' }, state: { kind: 'overlay', overlay: 'sidebar', open: true } };

/** Where a navigation or an overlay change leads; without a scope it stays on the action's own screen. */
function movedState(action: Interaction, scope: Scope, paths: ReadonlySet<string>): Outcome | undefined {
  const path = action.target?.split(/[?#]/, 1)[0].replace(/\/+$/, "") || "/";
  if (action.target && NAVIGATION.has(action.action) && paths.has(path)) {
    return { scope: { route: path, entryMode: null }, state: { kind: 'base' } };
  }
  if (action.action === 'drawer-open') return SIDEBAR;
  if (action.action === 'drawer-close' && scope.route !== null) return { state: { kind: 'base' } };
  if (!action.target && (action.action === 'back' || action.action === 'drawer-close')) {
    return { resolution: 'conditional', state: { kind: 'history', action: action.action,
      label: action.action === 'back' ? 'Previous screen, when available' : 'Screen behind the sidebar' } };
  }
  if (action.target && ['sheet-open', 'sheet-close'].includes(action.action)) {
    return { state: { kind: 'overlay', overlay: action.target, open: action.action.endsWith('-open') } };
  }
}

function outcomeOf(action: Interaction, scope: Scope, paths: Set<string>): Outcome | undefined {
  const resolved = action.resolution !== 'unresolved';
  const requested = resolved ? requestedState(action) : undefined;
  const moved = requested ? { state: requested } : resolved ? movedState(action, scope, paths) : undefined;
  const leaves = action.externalHost && (NAVIGATION.has(action.action) || action.action === 'open-url');
  const outside: Interaction['resolution'] | undefined = leaves && action.targetExpression ? 'conditional' : undefined;
  if (moved) return { resolution: outside, ...moved };
  if (leaves && action.externalHost) {
    return { resolution: outside, state: { kind: 'external', host: action.externalHost, label: `External · ${action.externalHost}` } };
  }
  const target = action.targetSegments && NAVIGATION.has(action.action) ? templateMatch(paths, action.targetSegments) : null;
  return target ? { scope: { route: target, entryMode: null }, state: { kind: 'base' }, resolution: 'conditional' } : undefined;
}

function matchesValue(match: BoundRenderMatch, value: unknown): boolean {
  switch (match.kind) {
    case 'equals': return value === match.value;
    case 'not-equals': return value !== match.value;
    case 'truthy': return Boolean(value);
    case 'falsy': return !value;
  }
}

/** Whether a write of the state can make the branch render. */
function triggers(state: State, branch: RenderBranch): boolean {
  if (state.kind !== 'local' && state.kind !== 'zustand') return false;
  const values = state.value.kind === 'literal' ? [state.value.value] : state.value.choices ?? [];
  return values.some(value => branch.matches?.some(match => match.binding === state.binding && matchesValue(match, value)));
}

/** Whether the branch is on screen whenever the action can be used. */
function showsDuring(branch: RenderBranch, action: Interaction): boolean {
  const closing = action.event === 'onClose' || action.event === 'onDismiss';
  return (branch.status !== 'overlay' || closing) && branch.conditions.every(guard =>
    action.conditions.some(condition => condition.expression === guard.expression && condition.when === guard.when));
}

export function buildGraph(routes: Route[], actions: Interaction[], branches: RenderBranch[]): InteractionGraph {
  const nodes = new Map<string, Node>();
  const edges: Edge[] = [];
  const inSidebar = (entryMode: string | null) => entryMode === 'sidebar' || entryMode === 'open-drawer';
  const paths = new Set(routes.map(route => route.route));
  function node(scope: Scope, state: State): string {
    const id = stableId([scope.route, scope.entryMode, scope.layout ?? null, state]);
    if (!nodes.has(id)) nodes.set(id, { ...scope, id, state });
    return id;
  }
  for (const route of routes) node({ route: route.route, entryMode: null }, { kind: 'base' });
  const lead = (outcome: Outcome, own: Scope) => node(outcome.scope ?? own, outcome.state);
  const sourceKey = ({ route, entryMode, layout, source }: Scope & { source: RenderBranch['source'] }) =>
    JSON.stringify([route, entryMode, layout ?? null, source.path, source.line, source.column]);
  const viewsBySource = Map.groupBy(branches, sourceKey);

  for (const action of actions) {
    const scope = {
      route: action.route,
      entryMode: action.route === null ? action.entryMode : null,
      ...(action.layout ? { layout: action.layout } : {}),
    };
    const views = (viewsBySource.get(sourceKey(action)) ?? []).filter(branch => showsDuring(branch, action));
    const origin = views.length === 1 ? views[0] : undefined;
    const from = inSidebar(action.entryMode) ? lead(SIDEBAR, scope) :
      origin ? node(scope, { kind: 'render', branch: origin.id, status: origin.status })
        : node(scope, { kind: 'base' });
    const outcome = outcomeOf(action, scope, paths);
    edges.push({ action: action.id, from, to: outcome ? lead(outcome, scope) : null, conditions: action.conditions,
      resolution: outcome ? outcome.resolution ?? action.resolution : 'unresolved' });
  }

  const byOutcome = Map.groupBy(edges.filter(edge => edge.to !== null), edge => edge.to);
  const stateNodes = Map.groupBy([...nodes.values()].filter(item => item.state.kind === 'local' || item.state.kind === 'zustand'),
    item => JSON.stringify([item.route, item.entryMode, item.layout]));
  const renderEdges: RenderEdge[] = [];
  for (const branch of branches) {
    const scope = {
      route: branch.route,
      entryMode: branch.route === null ? branch.entryMode : null,
      ...(branch.layout ? { layout: branch.layout } : {}),
    };
    const from = branch.entryMode === 'open-drawer' ? lead(SIDEBAR, scope) : node(scope, { kind: 'base' });
    const to = node(scope, { kind: 'render', branch: branch.id, status: branch.status });
    const scoped = stateNodes.get(JSON.stringify([scope.route, scope.entryMode, scope.layout])) ?? [];
    renderEdges.push({ from, to, branch: branch.id, triggers: [] });
    for (const item of scoped.filter(({ state }) => triggers(state, branch))) {
      renderEdges.push({ from: item.id, to, branch: branch.id,
        triggers: (byOutcome.get(item.id) ?? []).map(edge => edge.action) });
    }
  }

  return { nodes: [...nodes.values()], edges, renderEdges };
}
