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

function interactionMap(value: unknown): InteractionMap {
  const lists = record(value) && value.schema === 'fuzzer-interaction-map/1' && record(value.graph)
    ? [value.routes, value.interactions, value.graph.nodes, value.graph.edges] : [undefined];
  if (!lists.every(Array.isArray)) throw new Error('The deployment does not contain a valid interaction graph.');
  return value as InteractionMap;
}

function routeIndex() {
  const byRoute = new Map<string, RouteGroup>();
  function group(scope: Scope, source?: string): RouteGroup {
    const id = scopeKey(scope);
    const existing = byRoute.get(id);
    if (existing) return existing;
    const created = { id, ...routeNames(scope), source, actions: [], branches: [] };
    byRoute.set(id, created);
    return created;
  }
  return { byRoute, group };
}

/** Each interaction with its edge and the two nodes the edge joins. */
function readActions({ interactions, graph }: InteractionMap): Map<string, Action> {
  const nodes = new Map(graph.nodes.map(node => [node.id, node]));
  const edges = new Map(graph.edges.map(edge => [edge.action, edge]));
  const byAction = new Map<string, Action>();
  for (const candidate of interactions) {
    const edge = edges.get(candidate.id);
    const from = edge && nodes.get(edge.from);
    const to = edge?.to ? nodes.get(edge.to) : null;
    if (!edge || !from || (edge.to && !to) || byAction.has(candidate.id)) {
      throw new Error('The interaction graph contains a missing or duplicate link.');
    }
    byAction.set(candidate.id, { ...candidate, edge, from, to: to ?? null });
  }
  return byAction;
}

function readTriggers({ graph }: InteractionMap, byAction: ReadonlyMap<string, Action>): Map<string, string[]> {
  const branches = new Map<string, Set<string>>();
  for (const edge of graph.renderEdges ?? []) {
    const ids = branches.get(edge.branch) ?? new Set<string>();
    for (const id of edge.triggers) if (byAction.has(id)) ids.add(id);
    branches.set(edge.branch, ids);
  }
  return new Map([...branches].map(([id, triggers]) => [id, [...triggers]]));
}

const FAMILY_ORDER = ['App', 'Shared', 'Algorithms', 'Tamil', 'Coding Agent', 'Dashboards'];

export function readMap(value: unknown): MapIndex {
  const map = interactionMap(value);
  const { byRoute, group } = routeIndex();
  for (const route of map.routes) group(route, route.source);
  const byAction = readActions(map);
  for (const action of byAction.values()) group(action, action.layout).actions.push(action);
  const byBranch = new Map<string, RenderBranch>();
  for (const branch of map.renderBranches ?? []) {
    group(branch, branch.layout).branches.push(branch);
    byBranch.set(branch.id, branch);
  }
  const priorities = (map.priorities ?? []).filter(priority => byAction.has(priority.candidate));
  const revision = map.sourceRevision;
  return {
    routes: [...byRoute.values()].sort((first, second) =>
      FAMILY_ORDER.indexOf(first.family) - FAMILY_ORDER.indexOf(second.family) || first.path.localeCompare(second.path)),
    byRoute, byAction, byBranch, byPriority: new Map(priorities.map(priority => [priority.candidate, priority])),
    rankingEvidence: map.rankingEvidence, nodeCount: new Set(map.graph.nodes.map(node => node.id)).size,
    branchTriggers: readTriggers(map, byAction),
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

function searchable(action: Action): string {
  return [actionName(action), action.event, action.action, action.component, action.target, outcome(action)]
    .join(' ').toLowerCase();
}

/** The routes a search and a resolution filter leave, and the actions they leave in one route. */
export function filterMap(routes: readonly RouteGroup[], search: string, filter: 'all' | Resolution) {
  const query = search.trim().toLowerCase();
  const matches = (group: RouteGroup) => `${group.label} ${group.path} ${group.family}`.toLowerCase().includes(query);
  const actionsOf = (group: RouteGroup) => group.actions.filter(item => (filter === 'all' || item.edge.resolution === filter) &&
    (!query || matches(group) || searchable(item).includes(query)));
  return { actionsOf, visible: routes.filter(group => (filter === 'all' && matches(group)) || actionsOf(group).length > 0) };
}

const NO_CONNECTION = 'With no connection, the control sends nothing. ';
const NO_TERMINAL = 'With no terminal connection, the control sends nothing. ';

function browserOutcome({ operation, requiresConnection }: NonNullable<Action['browserRequest']>): string {
  if (operation === 'reconnect')
    return 'The current connection closes if it exists. With an active subscriber, the app requests a new connection, which can succeed or report an error.';
  return `${requiresConnection ? NO_CONNECTION : ''}An open socket can send the request. A closed socket drops it.`;
}

function terminalOutcome({ operation, requiresConnection }: NonNullable<Action['terminalRequest']>): string {
  if (operation === 'reconnect')
    return 'The current terminal connection closes if it exists. With an active subscriber, the app requests a new connection, which can return output or report an error.';
  const sent = operation === 'resize'
    ? 'Unchanged dimensions send nothing. Changed dimensions are sent when a terminal is attached, or saved for attachment.'
    : 'An open socket sends the input. A closed socket drops it.';
  return `${requiresConnection ? NO_TERMINAL : ''}${sent}`;
}

const OUTCOMES: readonly ((action: Action) => string | undefined)[] = [
  ({ editorHistory: history }) => history && `Restore the ${history.operation === 'undo' ? 'previous' : 'next'} document and selection when the editor has that history entry. Otherwise the editor document stays as it is.`,
  ({ clipboardEffect: clipboard }) => clipboard && (clipboard.operation === 'read'
    ? 'The clipboard can return text or an empty string. Access can also fail.'
    : 'The system can accept the new clipboard text or reject the write.'),
  ({ keyboardDismiss: keyboard }) => keyboard && (keyboard.surface === 'editor'
    ? 'A focused editor can lose focus and hide its keyboard. An unfocused editor stays unfocused.'
    : 'An open native keyboard can close. If it is already closed, the screen stays as it is.'),
  ({ browserRequest }) => browserRequest && browserOutcome(browserRequest),
  ({ terminalRequest }) => terminalRequest && terminalOutcome(terminalRequest),
  ({ sheetDismiss: sheet }) => sheet && `${sheet.callback === 'onClose'
    ? 'On dismissal, the sheet runs its onClose callback.'
    : 'On dismissal, the sheet runs the supplied callback. Some skins also run onClose.'} An animated skin can skip the callback if a dismissal is already in progress or the animation is interrupted.`,
  ({ abortRequest }) => abortRequest && 'An active controller signals cancellation. A signal that has already aborted stays aborted. Any operation using the signal decides how to respond.',
];

/** What can happen when the control runs, in words: what the graph alone does not settle. */
export function possibleOutcomes(action: Action): string[] {
  return OUTCOMES.flatMap(describe => describe(action) || []);
}

/** The code the action was read from, when the graph keeps it. */
export function sourceExpression(action: Action): string | undefined {
  const effects = [action.editorHistory, action.clipboardEffect, action.editorInsert, action.keyboardDismiss, action.browserRequest,
    action.terminalRequest, action.sheetDismiss].map(effect => effect?.expression);
  return [action.handlerExpression, action.targetExpression, action.queryRefetch, ...effects, action.abortRequest,
    action.stateEffect?.value.expression].find(Boolean);
}
