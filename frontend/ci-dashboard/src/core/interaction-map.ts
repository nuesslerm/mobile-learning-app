export type Resolution = 'resolved' | 'conditional' | 'unresolved';
export type Scope = { route: string | null; entryMode?: string | null; layout?: string };
export type Location = { path: string; line: number; column: number };
export type Condition = { expression: string; when: boolean };

export type Interaction = Scope & {
  id: string;
  component: string;
  action: string;
  event?: string;
  selector: { strategy: string; value?: string; expression?: string } | null;
  source: Location;
  label?: string | null;
  target: string | null;
  targetExpression?: string;
  handlerExpression?: string;
  queryRefetch?: string;
  editorHistory?: { operation: 'undo' | 'redo'; expression: string };
  clipboardEffect?: { operation: 'read' | 'write'; expression: string };
  editorInsert?: { expression: string; input?: string };
  keyboardDismiss?: { surface: 'native' | 'editor'; expression: string };
  browserRequest?: { operation: string; expression: string; requiresConnection: boolean };
  terminalRequest?: { operation: 'reconnect' | 'write' | 'resize'; expression: string; requiresConnection: boolean };
  sheetDismiss?: { expression: string; callback: 'onClose' | 'after' };
  abortRequest?: string;
  conditions: Condition[];
  resolution: Resolution;
  stateEffect?: { storage: string; state: string; source: Location; store?: string; operation?: string; storeArguments?: readonly string[];
    value: { kind: string; value?: unknown; expression?: string; choices?: (string | number | boolean | null)[] } };
};
export type GraphNode = Scope & {
  id: string;
  state: { kind: string; label?: string; status?: string; overlay?: string; open?: boolean; branch?: string };
};
export type ActionEdge = { action: string; from: string; to: string | null; resolution: Resolution };
export type RenderBranch = Scope & {
  id: string;
  status: string;
  label?: string;
  source: Location;
  conditions: Condition[];
  selector?: Interaction['selector'];
};
export type ActionPriority = {
  candidate: string;
  score: number;
  weights: Record<string, number>;
  estimatedMs: number;
  observedTransitions: number;
};
export type RankingEvidence = { label: string; sourceRun: string };
export type InteractionMap = {
  sourceRevision?: string;
  routes: { route: string; source: string; dynamic: boolean }[];
  interactions: Interaction[];
  renderBranches?: RenderBranch[];
  priorities?: ActionPriority[];
  rankingEvidence?: RankingEvidence;
  graph: {
    nodes: GraphNode[];
    edges: ActionEdge[];
    renderEdges?: { from: string; to: string; branch: string; triggers: string[] }[];
  };
};

export type Action = Interaction & { edge: ActionEdge; from: GraphNode; to: GraphNode | null };
export type RouteGroup = {
  id: string;
  family: string;
  label: string;
  path: string;
  source?: string;
  actions: Action[];
  branches: RenderBranch[];
};
export type MapIndex = {
  routes: RouteGroup[];
  byRoute: Map<string, RouteGroup>;
  byAction: Map<string, Action>;
  byBranch: Map<string, RenderBranch>;
  byPriority: Map<string, ActionPriority>;
  rankingEvidence?: RankingEvidence;
  branchTriggers: Map<string, string[]>;
  nodeCount: number;
  revision: string;
};

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function scopeKey(scope: Scope): string {
  return scope.route ?? (scope.layout ? `layout:${scope.layout}` : 'sidebar');
}

const FAMILIES: Record<string, string> = {
  leetcode: 'Algorithms', tamil: 'Tamil', 'coding-agent': 'Coding Agent', dashboards: 'Dashboards',
};

export function words(name: string): string {
  if (!name) return 'Home';
  const label = name.replace(/^\[(.+)\]$/, '$1').replace(/([a-z0-9])([A-Z])/g, '$1 $2').replace(/[-_]/g, ' ');
  return label[0].toUpperCase() + label.slice(1);
}

function routeNames(scope: Scope): Pick<RouteGroup, 'family' | 'label' | 'path'> {
  if (scope.route === null) {
    if (!scope.layout) return { family: 'Shared', label: 'Sidebar', path: 'App sidebar' };
    const relative = scope.layout.split('/app/').at(-1) ?? scope.layout;
    const prefix = relative.split('/').slice(0, -1).join('/');
    return { family: 'Shared', label: prefix ? `${words(prefix)} layout` : 'App layout', path: relative };
  }
  const route = scope.route;
  const [family] = route.slice(1).split('/');
  const parts = route.split('/').filter(Boolean);
  const last = parts.at(-1) ?? '';
  const dynamic = /^\[(.+)\]$/.exec(last)?.[1];
  const parent = parts.at(-2);
  const base = dynamic === 'id' && parent ? words(parent.replace(/s$/, '')) : words(last);
  const label = dynamic ? `${base.replace(/ Id$/i, '')} detail` : base;
  return { family: FAMILIES[family] ?? 'App', label, path: route };
}

export function readMap(value: unknown): MapIndex {
  if (!record(value) || value.schema !== 'fuzzer-interaction-map/1' || !Array.isArray(value.routes) ||
      !Array.isArray(value.interactions) || !record(value.graph) ||
      !Array.isArray(value.graph.nodes) || !Array.isArray(value.graph.edges)) {
    throw new Error('The deployment does not contain a valid interaction graph.');
  }
  const map = value as InteractionMap;
  const byRoute = new Map<string, RouteGroup>();
  const byAction = new Map<string, Action>();
  const byBranch = new Map<string, RenderBranch>();
  const byPriority = new Map<string, ActionPriority>();
  const nodes = new Map(map.graph.nodes.map(node => [node.id, node]));
  const edges = new Map(map.graph.edges.map(edge => [edge.action, edge]));
  function group(scope: Scope, source?: string): RouteGroup {
    const id = scopeKey(scope);
    const existing = byRoute.get(id);
    if (existing) return existing;
    const created = { id, ...routeNames(scope), source, actions: [], branches: [] };
    byRoute.set(id, created);
    return created;
  }
  for (const route of map.routes) group(route, route.source);
  for (const candidate of map.interactions) {
    const edge = edges.get(candidate.id);
    const from = edge && nodes.get(edge.from);
    const to = edge?.to ? nodes.get(edge.to) : null;
    if (!edge || !from || (edge.to && !to) || byAction.has(candidate.id)) {
      throw new Error('The interaction graph contains a missing or duplicate link.');
    }
    const action = { ...candidate, edge, from, to: to ?? null };
    byAction.set(action.id, action);
    group(action, action.layout).actions.push(action);
  }
  for (const branch of map.renderBranches ?? []) {
    group(branch, branch.layout).branches.push(branch);
    byBranch.set(branch.id, branch);
  }
  for (const priority of map.priorities ?? []) {
    if (byAction.has(priority.candidate)) byPriority.set(priority.candidate, priority);
  }
  const branches = new Map<string, Set<string>>();
  for (const edge of map.graph.renderEdges ?? []) {
    const ids = branches.get(edge.branch) ?? new Set<string>();
    for (const id of edge.triggers) if (byAction.has(id)) ids.add(id);
    branches.set(edge.branch, ids);
  }
  const revision = map.sourceRevision;
  const order = ['App', 'Shared', 'Algorithms', 'Tamil', 'Coding Agent', 'Dashboards'];
  const routes = [...byRoute.values()].sort((first, second) =>
    order.indexOf(first.family) - order.indexOf(second.family) || first.path.localeCompare(second.path));
  return {
    routes, byRoute, byAction, byBranch, byPriority, rankingEvidence: map.rankingEvidence, nodeCount: nodes.size,
    branchTriggers: new Map([...branches].map(([id, triggers]) => [id, [...triggers]])),
    revision: revision && /^[\da-f]{40}$/i.test(revision) ? revision : 'dev',
  };
}

export function actionName(action: Action): string {
  if (action.label) return action.label;
  const selector = action.selector;
  if (selector?.value) return selector.strategy === 'id' ? words(selector.value) : selector.value;
  if (action.action === 'close' || action.action === 'dismiss') return words(action.action);
  return selector?.expression ?? words(action.event ?? action.action);
}

export function outcome(action: Action): string {
  const { to } = action;
  if (!to) return 'Unresolved destination';
  if (to.state.kind === 'base') return to.route ?? 'Shared screen';
  if (to.state.kind === 'overlay') return `${words(to.state.overlay ?? 'overlay')} ${to.state.open ? 'opens' : 'closes'}`;
  return to.state.label ?? words(to.state.status ?? to.state.kind);
}

export function groupKey(node: GraphNode): string {
  return scopeKey(node);
}

export function sourceUrl(revision: string, source: Location): string {
  const path = source.path.split('/').map(encodeURIComponent).join('/');
  return `https://github.com/nuesslerm/mobile-learning-app/blob/${revision}/${path}#L${source.line}`;
}
