import path from 'node:path';
import type * as ts from 'typescript';
import {
  ACTION_PROPS, FALLBACK_KINDS, guardContext, handlerActions, isSheet, literal, location, properties,
  selector, sheetSetters, stableId, targetOf, unwrap,
} from './source.mts';
import type { Compiler, Condition, Declaration, Effect, GuardContext, Props, Selector, SourceFilter } from './source.mts';

export const SCHEMA = 'fuzzer-interaction-map/1';
const ROUTE_FILE = /\.[jt]sx?$/;

export type Route = { route: string; source: string; dynamic: boolean; entryModes: string[]; resolution: Resolution };
type Resolution = 'resolved' | 'conditional' | 'unresolved';
export type Interaction = {
  id: string;
  route: string | null;
  entryMode: string | null;
  component: string;
  element?: string;
  action: string;
  event?: string;
  selector: Selector | null;
  label?: string | null;
  target: string | null;
  targetExpression?: string;
  resolution: Resolution;
  conditions: Condition[];
  template: boolean;
  source: ReturnType<typeof location>;
  handlerExpression?: string;
};
export type InteractionMap = { schema: typeof SCHEMA; routes: Route[]; interactions: Interaction[] };
type Context = {
  relative: (filename: string) => string;
  declaration: Declaration;
  isSource: SourceFilter;
};
type Entry = { route: string | null; source: string; entryMode?: string };
type Sources = { program: ts.Program; files: string[]; registry: string; router: string };

function routeOf(app: string, filename: string): string {
  const parts = path.relative(app, filename).replace(ROUTE_FILE, '').split(path.sep)
    .filter(part => !(part.startsWith('(') && part.endsWith(')')));
  if (parts.at(-1) === 'index') parts.pop();
  return '/' + parts.join('/');
}

function symbolResolver(ts: Compiler, checker: ts.TypeChecker) {
  function resolve(symbol: ts.Symbol | undefined) {
    return symbol && (symbol.flags & ts.SymbolFlags.Alias) ? checker.getAliasedSymbol(symbol) : symbol;
  }
  return {
    declaration(node: ts.Node) {
      const symbol = resolve(checker.getSymbolAtLocation(node));
      return symbol?.valueDeclaration ?? symbol?.declarations?.[0];
    },
    exported(source: ts.SourceFile | undefined, name: string) {
      const module = source && checker.getSymbolAtLocation(source);
      const symbol = module && resolve(checker.getExportsOfModule(module).find(item => item.name === name));
      return symbol?.valueDeclaration ?? symbol?.declarations?.[0];
    },
  };
}

function componentOf(ts: Compiler, node: ts.Node | undefined, declaration: Declaration,
                     seen = new Set<ts.Node>()): ts.SignatureDeclaration | null {
  node = unwrap(ts, node);
  if (!node || seen.has(node)) return null;
  seen.add(node);
  if (ts.isFunctionLike(node)) return node;
  if (ts.isVariableDeclaration(node)) return componentOf(ts, node.initializer, declaration, seen);
  if (ts.isExportAssignment(node)) return componentOf(ts, node.expression, declaration, seen);
  if (ts.isIdentifier(node) || ts.isPropertyAccessExpression(node)) {
    return componentOf(ts, declaration(node), declaration, seen);
  }
  if (ts.isCallExpression(node) && /(?:^|\.)(?:profiledRoute|memo|forwardRef)$/.test(node.expression.getText())) {
    for (const argument of node.arguments) {
      const component = componentOf(ts, argument, declaration, seen);
      if (component) return component;
    }
  }
  return null;
}

function drawerEntries(ts: Compiler, node: ts.Node | undefined, relative: Context["relative"]): Interaction[] {
  if (!node || !ts.isVariableDeclaration(node)) return [];
  const registry = unwrap(ts, node.initializer);
  if (!registry || !ts.isArrayLiteralExpression(registry)) return [];
  return registry.elements.filter(ts.isObjectLiteralExpression).flatMap(entry => {
    const props = new Map(entry.properties.filter(ts.isPropertyAssignment).map(prop => [prop.name.getText(), prop.initializer]));
    const target = literal(ts, props.get('href'));
    const control = literal(ts, props.get('testID'));
    return target && control ? [{
      id: stableId(['sidebar', control]), route: null, entryMode: 'sidebar', component: 'AppDrawerContent',
      action: 'sidebar-select', selector: { strategy: 'id', value: control }, label: literal(ts, props.get('label')),
      target, resolution: 'resolved', conditions: [{ expression: 'sidebar is open', when: true }],
      template: false, source: location(entry, relative),
    }] : [];
  });
}

function collectRoute(ts: Compiler, context: Context, entry: Entry, component: ts.SignatureDeclaration | null): Interaction[] {
  const { relative, declaration, isSource } = context;
  const active = new Set<ts.Node>();
  const candidates: Interaction[] = [];
  const occurrences = new Map<string, number>();

  function scan(owner: ts.SignatureDeclaration | null, supplied: Props = new Map(),
                inherited: GuardContext = { guards: [], repeated: false }): void {
    if (!owner || active.has(owner) || !isSource(owner)) return;
    active.add(owner);
    const bindings = new Map<ts.Node | undefined, ts.Node | undefined>();
    const parameter = owner.parameters[0]?.name;
    if (parameter && ts.isObjectBindingPattern(parameter)) {
      for (const binding of parameter.elements) {
        const name = binding.propertyName?.getText() ?? binding.name.getText();
        if (supplied.has(name)) bindings.set(binding, supplied.get(name));
      }
    }
    const resolve: Declaration = symbol => {
      const resolved = declaration(symbol);
      return bindings.get(resolved) ?? resolved;
    };
    const parentName = owner.parent && 'name' in owner.parent ? (owner.parent as ts.NamedDeclaration).name : undefined;
    const componentName = owner.name?.getText() ?? parentName?.getText() ?? 'anonymous';
    const sheets = sheetSetters(ts, owner);

    function visit(node: ts.Node): void {
      if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
        const tag = node.tagName.getText();
        const props = new Map([...properties(ts, node)].map(([name, expression]) => [
          name, expression && ts.isIdentifier(expression)
            ? bindings.get(declaration(expression)) ?? expression : expression,
        ]));
        const control = selector(ts, props);
        const own = guardContext(ts, node, owner);
        const guards = [...inherited.guards, ...own.guards];
        const repeated = inherited.repeated || own.repeated;
        const disabled = props.get('disabled');
        if (props.has('disabled')) {
          guards.push({ expression: disabled?.getText() ?? 'true', when: false });
        }
        const effects: (Effect & { event: string })[] = [];
        if (props.has('href')) effects.push({ kind: 'link', argument: props.get('href'), event: 'href' });
        for (const event of ACTION_PROPS) {
          const handler = props.get(event);
          if (!handler) continue;
          const actions = handlerActions(ts, handler, sheets, resolve, isSource);
          const fallback = FALLBACK_KINDS.get(event);
          if (!actions.length && (fallback || isSheet(tag))) {
            actions.push({ kind: fallback ?? 'sheet-action', handlerExpression: handler.getText() });
          }
          effects.push(...actions.map(action => ({ ...action, event })));
        }

        for (const effect of effects) {
          const source = location(node, relative);
          const key = [entry.source, source.path, componentName, tag, control, effect.event, effect.kind];
          const occurrence = occurrences.get(JSON.stringify(key)) ?? 0;
          occurrences.set(JSON.stringify(key), occurrence + 1);
          const destination = targetOf(ts, effect);
          const layout = effect.event === 'onBack' && declaration(node.tagName);
          const courseBack = layout && relative(layout.getSourceFile().fileName)
            .endsWith('/features/tamil-writing/ui/library/CourseLayout.tsx');
          const customHeader = courseBack && props.has('header');
          const renderedControl: Selector | null = courseBack
            ? (customHeader ? null : { strategy: 'text', value: 'Back' })
            : control;
          const status = effect.handlerExpression || destination.targetExpression || customHeader ? 'unresolved'
            : guards.length || effect.guards?.length || repeated || renderedControl?.expression ? 'conditional' : 'resolved';
          candidates.push({
            id: stableId([...key, occurrence]), route: entry.route, entryMode: entry.entryMode ?? null, component: componentName,
            element: tag, action: effect.kind, event: effect.event, selector: renderedControl,
            ...destination, resolution: status, conditions: [...guards, ...(effect.guards ?? [])],
            template: repeated || Boolean(renderedControl?.expression), source,
            ...(effect.handlerExpression ? { handlerExpression: effect.handlerExpression } : {}),
          });
        }
        if (!effects.length) {
          scan(componentOf(ts, declaration(node.tagName), declaration), props, { guards, repeated });
        }
      }
      ts.forEachChild(node, visit);
    }
    visit(owner);
    active.delete(owner);
  }
  const guards = entry.entryMode === 'open-drawer' ? [{ expression: 'sidebar is open', when: true }] : [];
  scan(component, new Map(), { guards, repeated: false });
  return candidates;
}

export function buildMap(ts: Compiler, workspace: string, app: string, sources: Sources): InteractionMap {
  const { program, files, registry, router } = sources;
  const symbols = symbolResolver(ts, program.getTypeChecker());
  const relative = (filename: string) => path.relative(workspace, filename).split(path.sep).join('/');
  const roots = [app, path.join(workspace, 'frontend/libraries/skin/src/core')];
  const isSource: SourceFilter = node => roots.some(root => node.getSourceFile().fileName.startsWith(root + path.sep)) &&
    !node.getSourceFile().isDeclarationFile && !relative(node.getSourceFile().fileName).split('/').includes('node_modules');
  const drawerSource = program.getSourceFile(registry);
  const sidebar = drawerEntries(ts, symbols.exported(drawerSource, 'DESTINATIONS'), relative);
  const drawer = componentOf(ts, symbols.exported(drawerSource, 'AppDrawerContent'), symbols.declaration);
  const context = { ...symbols, relative, isSource };
  const drawerControls = collectRoute(ts, context, {
    route: null, source: relative(registry), entryMode: 'open-drawer',
  }, drawer);
  const routes: Route[] = [];
  const interactions = [...sidebar, ...drawerControls];
  for (const file of files) {
    const route = routeOf(router, file);
    const component = componentOf(ts, symbols.exported(program.getSourceFile(file), 'default'), symbols.declaration);
    const entry: Route = {
      route, source: relative(file), dynamic: /\[.+?\]/.test(route),
      entryModes: [
        'deep-link',
        ...(sidebar.some(item => item.target === route) ? ['sidebar'] : []),
        ...(drawerControls.some(item => item.target === route && item.action === 'push') ? ['drawer-push'] : []),
      ],
      resolution: component && isSource(component) ? 'resolved' : 'unresolved',
    };
    routes.push(entry);
    interactions.push(...collectRoute(ts, context, entry, component));
  }
  return { schema: SCHEMA, routes, interactions };
}
