'use strict';

const { createRequire } = require('node:module');
const path = require('node:path');
const {
  ACTION_PROPS, FALLBACK_KINDS, guardContext, handlerActions, isSheet, literal, location, properties,
  selector, sheetSetters, stableId, targetOf, unwrap,
} = require('./interaction_source.cjs');

const SCHEMA = 'fuzzer-interaction-map/1';
const ROUTE_FILE = /\.[jt]sx?$/;

function routeOf(app, filename) {
  const parts = path.relative(app, filename).replace(ROUTE_FILE, '').split(path.sep)
    .filter(part => !(part.startsWith('(') && part.endsWith(')')));
  if (parts.at(-1) === 'index') parts.pop();
  return '/' + parts.join('/');
}

function sourceProgram(ts, app) {
  const config = ts.readConfigFile(path.join(app, 'tsconfig.json'), ts.sys.readFile);
  if (config.error) throw new Error(ts.flattenDiagnosticMessageText(config.error.messageText, '\n'));
  const parsed = ts.parseJsonConfigFileContent(config.config, ts.sys, app);
  const router = path.join(app, 'app');
  const files = ts.sys.readDirectory(router, ['.ts', '.tsx', '.js', '.jsx'])
    .filter(file => !/^[_+]/.test(path.basename(file)) && !file.endsWith('.d.ts')).sort();
  if (!files.length) throw new Error(`No Expo routes found under ${router}`);
  const registry = path.join(app, 'features/shell/src/ui/AppDrawerContent.tsx');
  const program = ts.createProgram([...files, ...(ts.sys.fileExists(registry) ? [registry] : [])], parsed.options);
  return { program, files, registry, router };
}

function symbolResolver(ts, checker) {
  function resolve(symbol) {
    return symbol && (symbol.flags & ts.SymbolFlags.Alias) ? checker.getAliasedSymbol(symbol) : symbol;
  }
  return {
    declaration(node) {
      const symbol = resolve(checker.getSymbolAtLocation(node));
      return symbol?.valueDeclaration ?? symbol?.declarations?.[0];
    },
    exported(source, name) {
      const module = source && checker.getSymbolAtLocation(source);
      const symbol = module && resolve(checker.getExportsOfModule(module).find(item => item.name === name));
      return symbol?.valueDeclaration ?? symbol?.declarations?.[0];
    },
  };
}

function componentOf(ts, node, declaration, seen = new Set()) {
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

function drawerEntries(ts, node, relative) {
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

function collectRoute(ts, context, entry, component) {
  const { relative, declaration, isSource } = context;
  const active = new Set();
  const candidates = [];
  const occurrences = new Map();

  function scan(owner, supplied = new Map(), inherited = { guards: [], repeated: false }) {
    if (!owner || active.has(owner) || !isSource(owner)) return;
    active.add(owner);
    const bindings = new Map();
    const parameter = owner.parameters[0]?.name;
    if (parameter && ts.isObjectBindingPattern(parameter)) {
      for (const binding of parameter.elements) {
        const name = binding.propertyName?.getText() ?? binding.name.getText();
        if (supplied.has(name)) bindings.set(binding, supplied.get(name));
      }
    }
    const resolve = symbol => {
      const resolved = declaration(symbol);
      return bindings.get(resolved) ?? resolved;
    };
    const componentName = owner.name?.getText() ?? owner.parent?.name?.getText() ?? 'anonymous';
    const sheets = sheetSetters(ts, owner);

    function visit(node) {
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
        const effects = [];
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
          const renderedControl = courseBack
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

function buildMap(workspace, app) {
  const ts = createRequire(path.join(app, 'package.json'))('typescript');
  const { program, files, registry, router } = sourceProgram(ts, app);
  const symbols = symbolResolver(ts, program.getTypeChecker());
  const relative = filename => path.relative(workspace, filename).split(path.sep).join('/');
  const roots = [app, path.join(workspace, 'frontend/libraries/skin/src/core')];
  const isSource = node => roots.some(root => node.getSourceFile().fileName.startsWith(root + path.sep)) &&
    !node.getSourceFile().isDeclarationFile && !relative(node.getSourceFile().fileName).split('/').includes('node_modules');
  const drawerSource = program.getSourceFile(registry);
  const sidebar = drawerEntries(ts, symbols.exported(drawerSource, 'DESTINATIONS'), relative);
  const drawer = componentOf(ts, symbols.exported(drawerSource, 'AppDrawerContent'), symbols.declaration);
  const context = { ...symbols, relative, isSource };
  const drawerControls = collectRoute(ts, context, {
    route: null, source: relative(registry), entryMode: 'open-drawer',
  }, drawer);
  const routes = [];
  const interactions = [...sidebar, ...drawerControls];
  for (const file of files) {
    const route = routeOf(router, file);
    const component = componentOf(ts, symbols.exported(program.getSourceFile(file), 'default'), symbols.declaration);
    const entry = {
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

if (require.main === module) {
  try {
    const workspace = path.resolve(process.argv[2]);
    const app = path.resolve(workspace, process.argv[3] ?? 'frontend/mla-tamagui');
    process.stdout.write(JSON.stringify(buildMap(workspace, app)) + '\n');
  } catch (error) {
    process.stderr.write(error.message + '\n');
    process.exitCode = 1;
  }
}

module.exports = { buildMap };
