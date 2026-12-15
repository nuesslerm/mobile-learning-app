import { stableId } from './source.mts';
import type { Interaction, Route } from './map.mts';
import type { Condition } from './source.mts';
import type { StateValue } from './state-effects.mts';
import type { RenderBranch, RenderStatus } from './render-states.mts';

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

export function buildGraph(routes: Route[], actions: Interaction[], branches: RenderBranch[]): InteractionGraph {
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
  const sourceKey = ({ route, entryMode, layout, source }: Scope & { source: RenderBranch['source'] }) =>
    JSON.stringify([route, entryMode, layout ?? null, source.path, source.line, source.column]);
  const viewsBySource = Map.groupBy(branches, sourceKey);

  for (const action of actions) {
    const scope = {
      route: action.route,
      entryMode: action.route === null ? action.entryMode : null,
      ...(action.layout ? { layout: action.layout } : {}),
    };
    const closing = action.event === 'onClose' || action.event === 'onDismiss';
    const views = (viewsBySource.get(sourceKey(action)) ?? []).filter(branch =>
      (branch.status !== 'overlay' || closing) && branch.conditions.every(guard =>
        action.conditions.some(condition => condition.expression === guard.expression && condition.when === guard.when)));
    const origin = views.length === 1 ? views[0] : undefined;
    const from = action.entryMode === 'sidebar' || action.entryMode === 'open-drawer' ? sidebar() :
      origin ? node(scope, { kind: 'render', branch: origin.id, status: origin.status })
        : node(scope, { kind: 'base' });
    let to: string | null = null;
    let resolution = action.resolution;
    const path = action.target?.split(/[?#]/, 1)[0].replace(/\/+$/, "") || "/";
    if (action.externalHost && (NAVIGATION.has(action.action) || action.action === 'open-url')) {
      to = node(scope, { kind: 'external', host: action.externalHost, label: `External · ${action.externalHost}` });
      if (action.targetExpression) resolution = 'conditional';
    }
    if (action.resolution !== 'unresolved') {
      if (action.stateEffect) {
        const { storage, binding, state, value } = action.stateEffect;
        to = node(scope, { kind: storage, binding, label: state, value });
      } else if (action.queryRefetch) {
        to = node(scope, { kind: 'query', action: action.id, label: 'Query refresh requested' });
      } else if (action.editorHistory) {
        const actionName = action.editorHistory.operation;
        to = node(scope, { kind: 'editor-history', action: actionName,
          label: actionName === 'undo' ? 'Undo requested' : 'Redo requested' });
      } else if (action.clipboardEffect) {
        const actionName = action.clipboardEffect.operation;
        to = node(scope, { kind: 'clipboard', action: actionName,
          label: actionName === 'read' ? 'Clipboard read requested' : 'Clipboard write requested' });
      } else if (action.editorInsert) {
        to = node(scope, { kind: 'editor-insert', label: 'Insert text at the editor selection' });
      } else if (action.keyboardDismiss) {
        const { surface } = action.keyboardDismiss;
        to = node(scope, { kind: 'keyboard-dismiss', surface,
          label: surface === 'editor' ? 'Editor blur requested' : 'Native keyboard dismissal requested' });
      } else if (action.shareRequest) {
        to = node(scope, { kind: 'share-request', label: 'Native share sheet requested' });
      } else if (action.routeParams) {
        to = node(scope, { kind: 'route-params', label: 'Route parameters updated' });
      } else if (action.browserRequest) {
        const { operation } = action.browserRequest;
        to = node(scope, { kind: 'browser-request', action: operation, label: `Browser ${operation} requested` });
      } else if (action.terminalRequest) {
        const { operation } = action.terminalRequest;
        to = node(scope, { kind: 'terminal-request', action: operation, label: `Terminal ${operation} requested` });
      } else if (action.sheetDismiss) {
        to = node(scope, { kind: 'sheet-dismiss', label: 'Bottom sheet dismissal requested' });
      } else if (action.abortRequest) {
        to = node(scope, { kind: 'abort-request', label: 'Abort signal requested' });
      } else if (action.target && NAVIGATION.has(action.action) && paths.has(path)) {
        to = node({ route: path, entryMode: null }, { kind: 'base' });
      } else if (action.action === 'drawer-open') {
        to = sidebar();
      } else if (action.action === 'drawer-close' && scope.route !== null) {
        to = node(scope, { kind: 'base' });
      } else if (!action.target && (action.action === 'back' || action.action === 'drawer-close')) {
        to = node(scope, { kind: 'history', action: action.action,
          label: action.action === 'back' ? 'Previous screen, when available' : 'Screen behind the sidebar' });
        resolution = 'conditional';
      } else if (action.target && ['sheet-open', 'sheet-close'].includes(action.action)) {
        to = node(scope, { kind: 'overlay', overlay: action.target, open: action.action.endsWith('-open') });
      }
    }
    if (to === null && action.targetSegments && NAVIGATION.has(action.action)) {
      const target = templateMatch(paths, action.targetSegments);
      if (target) {
        to = node({ route: target, entryMode: null }, { kind: 'base' });
        resolution = 'conditional';
      }
    }
    edges.push({ action: action.id, from, to, conditions: action.conditions,
      resolution: to === null ? 'unresolved' : resolution });
  }

  const byOutcome = Map.groupBy(edges.filter(edge => edge.to !== null), edge => edge.to);
  const stateNodes = Map.groupBy([...nodes.values()].filter(item => item.state.kind === 'local' || item.state.kind === 'zustand'),
    item => JSON.stringify([item.route, item.entryMode, item.layout]));
  const renderEdges: RenderEdge[] = [];
  for (const branch of branches) {
    const scope = {
      route: branch.route !== null ? branch.route : null,
      entryMode: branch.route === null ? branch.entryMode : null,
      ...(branch.layout ? { layout: branch.layout } : {}),
    };
    const from = branch.entryMode === 'open-drawer' ? sidebar() : node(scope, { kind: 'base' });
    const to = node(scope, { kind: 'render', branch: branch.id, status: branch.status });
    const scoped = stateNodes.get(JSON.stringify([scope.route, scope.entryMode, scope.layout])) ?? [];
    const matching = scoped.filter(({ state }) => {
      if (state.kind !== 'local' && state.kind !== 'zustand') return false;
      const values = state.value.kind === 'literal' ? [state.value.value]
        : state.value.choices ?? [];
      return values.some(value => branch.matches?.some(match => {
        if (match.binding !== state.binding) return false;
        switch (match.kind) {
          case 'equals': return value === match.value;
          case 'not-equals': return value !== match.value;
          case 'truthy': return Boolean(value);
          case 'falsy': return !value;
        }
      }));
    });
    renderEdges.push({ from, to, branch: branch.id, triggers: [] });
    for (const item of matching) {
      renderEdges.push({ from: item.id, to, branch: branch.id,
        triggers: (byOutcome.get(item.id) ?? []).map(edge => edge.action) });
    }
  }

  return { nodes: [...nodes.values()], edges, renderEdges };
}
