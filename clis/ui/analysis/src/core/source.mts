import { createHash } from 'node:crypto';
import type * as ts from 'typescript';
import { animatedWrite, localWrite, refWrite, zustandWrites } from './state-effects.mts';
import type { StateEffect, StateInput } from './state-effects.mts';

export type Compiler = typeof ts;
export type Declaration = (node: ts.Node) => ts.Node | undefined;
export type SourceFilter = (node: ts.Node) => boolean;
export type Condition = { expression: string; when: boolean };
export type GuardBranch = { expression: ts.Expression; when: boolean };
export type GuardContext = { guards: Condition[]; repeated: boolean; branches?: GuardBranch[] };
export type Props = ReadonlyMap<string, ts.Node | undefined>;
export type Selector = { strategy: 'id' | 'text'; value?: string; expression?: string; templateParts?: [string, string] };
export type EditorHistory = { operation: 'undo' | 'redo'; expression: string };
export type ClipboardEffect = { operation: 'read' | 'write'; expression: string };
export type EditorInsert = { expression: string; input?: string };
export type KeyboardDismiss = { surface: 'native' | 'editor'; expression: string };
export type ConnectionRequest = { operation: string; expression: string; requiresConnection: boolean };
export type SheetDismiss = { expression: string; callback: 'onClose' | 'after' };
export type ShareRequest = { expression: string };
export type RouteParams = { expression: string };
export type Effect = {
  kind: string;
  argument?: ts.Node;
  target?: string;
  guards?: Condition[];
  handlerExpression?: string;
  stateEffect?: StateEffect;
  queryRefetch?: string;
  editorHistory?: EditorHistory;
  clipboardEffect?: ClipboardEffect;
  editorInsert?: EditorInsert;
  keyboardDismiss?: KeyboardDismiss;
  shareRequest?: ShareRequest;
  routeParams?: RouteParams;
  browserRequest?: ConnectionRequest;
  terminalRequest?: ConnectionRequest;
  sheetDismiss?: SheetDismiss;
  abortRequest?: string;
  afterRouteGate?: true;
  fromParentDrawer?: true;
  fromSelectionInput?: true;
  afterOptionalHandler?: true;
  afterPromise?: true;
};

export function unwrap(ts: Compiler, node: ts.Node | undefined): ts.Node | undefined {
  while (node && (ts.isAsExpression(node) || ts.isSatisfiesExpression(node) ||
                 ts.isParenthesizedExpression(node) || ts.isNonNullExpression(node))) {
    node = node.expression;
  }
  return node;
}

/** What a `const` was given; undefined for any other declaration. */
export function constInitializer(ts: Compiler, binding: ts.Node | undefined): ts.Expression | undefined {
  return binding && ts.isVariableDeclaration(binding) && ts.isVariableDeclarationList(binding.parent) &&
    (binding.parent.flags & ts.NodeFlags.Const) ? binding.initializer : undefined;
}

export function literal(ts: Compiler, node: ts.Node | undefined): string | null {
  node = unwrap(ts, node);
  return node && ts.isStringLiteralLike(node) ? node.text : null;
}

export function withoutValue(ts: Compiler, node: ts.Node, declaration: Declaration): boolean {
  const expression = unwrap(ts, node);
  return Boolean(expression && (expression.kind === ts.SyntaxKind.NullKeyword ||
    ts.isVoidExpression(expression) ||
    (ts.isIdentifier(expression) && expression.text === 'undefined' && !declaration(expression))));
}

export function properties(ts: Compiler, node: ts.JsxOpeningLikeElement): Props {
  return new Map(node.attributes.properties.filter(ts.isJsxAttribute).map(({ name, initializer }) => [
    name.getText(), initializer && ts.isJsxExpression(initializer) ? initializer.expression : initializer,
  ]));
}

export function stableId(parts: readonly unknown[]): string {
  return createHash('sha256').update(JSON.stringify(parts)).digest('hex').slice(0, 24);
}

export function location(node: ts.Node, relative: (filename: string) => string) {
  const source = node.getSourceFile();
  const point = source.getLineAndCharacterOfPosition(node.getStart());
  return { path: relative(source.fileName), line: point.line + 1, column: point.character + 1 };
}

export function selector(ts: Compiler, props: Props): Selector | null {
  for (const [prop, strategy] of [['testID', 'id'], ['accessibilityLabel', 'text'], ['aria-label', 'text'], ['label', 'text']] as const) {
    const node = props.get(prop);
    if (!node) continue;
    const value = literal(ts, node);
    return value === null ? { strategy, expression: node.getText() } : { strategy, value };
  }
  return null;
}

export function withTestIdTemplate(ts: Compiler, control: Selector | null, props: Props): Selector | null {
  const testId = unwrap(ts, props.get('testID'));
  if (control?.strategy !== 'id' || !testId || !ts.isTemplateExpression(testId) ||
      !testId.head.text || testId.templateSpans.length !== 1) return control;
  return { ...control, templateParts: [testId.head.text, testId.templateSpans[0].literal.text] };
}

export function renderedLabel(ts: Compiler, node: ts.JsxOpeningLikeElement, declaration: Declaration): Selector | null {
  if (!ts.isJsxOpeningElement(node) || !/^(?:Pressable|TouchableOpacity|button|a)$/.test(node.tagName.getText())) {
    return null;
  }
  function text(child: ts.JsxChild): string | null {
    if (ts.isJsxText(child)) return child.text;
    if (ts.isJsxExpression(child)) {
      const expression = unwrap(ts, child.expression);
      if (!expression) return '';
      return literal(ts, ts.isIdentifier(expression) ? declaration(expression) : expression);
    }
    if (ts.isJsxSelfClosingElement(child) && child.tagName.getText() === 'Icon') return '';
    if (!ts.isJsxElement(child) || !/^(?:Text|PlacedText|span)$/.test(child.openingElement.tagName.getText())) return null;
    const props = properties(ts, child.openingElement);
    if (props.has('aria-hidden') || props.has('accessibilityElementsHidden') ||
        ACTION_PROPS.some(prop => props.has(prop))) return null;
    return childrenText(child.children);
  }
  function childrenText(children: readonly ts.JsxChild[]): string | null {
    const parts = children.map(text);
    return parts.includes(null) ? null : parts.join('');
  }
  const value = childrenText(node.parent.children)?.replace(/\s+/g, ' ').trim();
  return value ? { strategy: 'text', value } : null;
}

function exits(ts: Compiler, statement: ts.Statement | undefined): boolean {
  if (!statement) return false;
  if (ts.isReturnStatement(statement) || ts.isThrowStatement(statement)) return true;
  if (ts.isBlock(statement)) return statement.statements.some(child => exits(ts, child));
  return ts.isIfStatement(statement) &&
    exits(ts, statement.thenStatement) && exits(ts, statement.elseStatement);
}

/** The conditions an earlier `if` of the block leaves behind because one of its branches exits. */
function earlierExits(ts: Compiler, block: ts.Block, child: ts.Node): GuardBranch[] {
  const branches: GuardBranch[] = [];
  for (let index = block.statements.findIndex(statement => statement === child) - 1; index >= 0; index--) {
    const preceding = block.statements[index];
    if (!ts.isIfStatement(preceding)) continue;
    const thenExits = exits(ts, preceding.thenStatement);
    const elseExits = exits(ts, preceding.elseStatement);
    if (thenExits !== elseExits) branches.push({ expression: preceding.expression, when: elseExits });
  }
  return branches;
}

export function guardContext(ts: Compiler, node: ts.Node, boundary: ts.Node | null): GuardContext {
  const branches: GuardBranch[] = [];
  let repeated = false;
  for (let child = node; child.parent && child !== boundary; child = child.parent) {
    const parent = child.parent;
    if (ts.isBlock(parent)) branches.push(...earlierExits(ts, parent, child));
    if (ts.isIfStatement(parent) || ts.isConditionalExpression(parent)) {
      const condition = ts.isIfStatement(parent) ? parent.expression : parent.condition;
      const positive = ts.isIfStatement(parent) ? parent.thenStatement : parent.whenTrue;
      const negative = ts.isIfStatement(parent) ? parent.elseStatement : parent.whenFalse;
      if (child === positive || child === negative) {
        branches.push({ expression: condition, when: child === positive });
      }
    }
    if (ts.isBinaryExpression(parent) && child === parent.right &&
        parent.operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken) {
      branches.push({ expression: parent.left, when: true });
    }
    if (ts.isCallExpression(parent) && ts.isPropertyAccessExpression(parent.expression) &&
        ['map', 'flatMap'].includes(parent.expression.name.text) && parent.arguments.some(argument => argument === child)) {
      repeated = true;
    }
  }
  branches.reverse();
  return { branches, guards: branches.map(branch => ({ expression: branch.expression.getText(), when: branch.when })), repeated };
}

const NAVIGATION_METHODS = new Map([
  ['push', 'push'], ['replace', 'replace'], ['navigate', 'navigate'], ['dismissTo', 'dismiss-to'],
  ['back', 'back'], ['goBack', 'back'], ['dismiss', 'dismiss'], ['openDrawer', 'drawer-open'],
  ['closeDrawer', 'drawer-close'],
]);
const NAVIGATION_HELPERS = new Map([
  ['pushRoute', 'push'], ['backTo', 'back'], ['backOrReplace', 'back'],
]);
export const ACTION_PROPS = [
  'onPress', 'onSelect', 'onOpen', 'onBack', 'onClose', 'onDismiss', 'onOpenChange',
  'onClick', 'onLongPress', 'onChangeText', 'onValueChange', 'onCheckedChange', 'onChange', 'onSubmitEditing',
  'onSubmit', 'onScroll', 'onSwipe', 'onDrag', 'onDragEnd', 'onRefresh', 'onToggle', 'onAccessibilityTap',
];
const INPUT_EVENTS = new Set(['onSelect', 'onChangeText', 'onValueChange', 'onCheckedChange', 'onChange', 'onToggle', 'onOpenChange']);
export const FALLBACK_KINDS = new Map([
  ['onBack', 'back'], ['onClose', 'close'], ['onDismiss', 'dismiss'], ['onOpen', 'open'],
  ['onOpenChange', 'sheet-visibility'],
]);

function isLinking(ts: Compiler, receiver: ts.Identifier, declaration: Declaration): boolean {
  const file = receiver.getSourceFile();
  const binding = declaration(receiver);
  if (binding?.getSourceFile() === file && !ts.isImportSpecifier(binding) && !ts.isNamespaceImport(binding)) return false;
  return file.statements.some(statement => {
    if (!ts.isImportDeclaration(statement) || !ts.isStringLiteral(statement.moduleSpecifier) ||
        !['react-native', 'expo-linking'].includes(statement.moduleSpecifier.text)) return false;
    const names = statement.importClause?.namedBindings;
    if (!names) return false;
    if (ts.isNamespaceImport(names)) return statement.moduleSpecifier.text === 'expo-linking' && names.name.text === receiver.text;
    return names.elements.some(item =>
      (item.propertyName ?? item.name).text === 'Linking' && item.name.text === receiver.text);
  });
}

function drawerDispatch(ts: Compiler, arg: ts.Node | undefined): 'drawer-open' | 'drawer-close' | undefined {
  if (!arg || !ts.isObjectLiteralExpression(arg)) return undefined;
  const type = arg.properties.filter(ts.isPropertyAssignment).find(prop => prop.name.getText() === 'type');
  const action = type && literal(ts, type.initializer);
  if (action === 'OPEN_DRAWER') return 'drawer-open';
  return action === 'CLOSE_DRAWER' ? 'drawer-close' : undefined;
}

function routerAction(ts: Compiler, call: ts.CallExpression, callee: ts.PropertyAccessExpression): Effect | null {
  const receiver = callee.expression.getText();
  const fromParentDrawer = /^(?:nav|navigation)\.getParent\(\)$/.test(receiver);
  if (!/^(?:router|nav|navigation|drawer)$/.test(receiver) && !fromParentDrawer) return null;
  const name = callee.name.text;
  const drawer = name === 'dispatch' && drawerDispatch(ts, call.arguments[0]);
  if (drawer) return { kind: drawer, target: 'sidebar', ...(fromParentDrawer ? { fromParentDrawer: true } : {}) };
  if (name === 'setParams') return { kind: 'route-params', routeParams: { expression: call.getText() } };
  const kind = NAVIGATION_METHODS.get(name);
  return kind ? { kind, argument: call.arguments[0] } : null;
}

function callAction(ts: Compiler, call: ts.CallExpression, sheets: ReadonlyMap<string, string>,
                    declaration: Declaration): Effect | null {
  const callee = unwrap(ts, call.expression);
  const arg = call.arguments[0];
  if (callee && ts.isPropertyAccessExpression(callee)) {
    const opensUrl = callee.name.text === 'openURL' && ts.isIdentifier(callee.expression) &&
      isLinking(ts, callee.expression, declaration);
    return opensUrl ? { kind: 'open-url', argument: arg } : routerAction(ts, call, callee);
  }
  if (!callee || !ts.isIdentifier(callee)) return null;
  const helper = NAVIGATION_HELPERS.get(callee.text);
  if (helper) return { kind: helper, argument: arg };
  const sheet = sheets.get(callee.text);
  if (sheet && arg?.kind === ts.SyntaxKind.TrueKeyword) return { kind: 'sheet-open', target: sheet };
  return sheet && arg?.kind === ts.SyntaxKind.FalseKeyword ? { kind: 'sheet-close', target: sheet } : null;
}

export function sheetSetters(ts: Compiler, boundary: ts.Node): Map<string, string> {
  const setters = new Map<string, string>();
  const sheets = new Map<string, string>();
  function visit(node: ts.Node): void {
    const initializer = ts.isVariableDeclaration(node) ? unwrap(ts, node.initializer) : undefined;
    if (ts.isVariableDeclaration(node) && ts.isArrayBindingPattern(node.name) &&
        initializer && ts.isCallExpression(initializer) &&
        /(?:^|\.)useState$/.test(initializer.expression.getText())) {
      const [state, setter] = node.name.elements;
      if (state && setter && ts.isBindingElement(state) && ts.isBindingElement(setter)) {
        setters.set(state.name.getText(), setter.name.getText());
      }
    }
    if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
      const tag = node.tagName.getText();
      if (isSheet(tag)) {
        const props = properties(ts, node);
        const state = unwrap(ts, props.get('open') ?? props.get('visible'));
        if (state && ts.isIdentifier(state)) sheets.set(state.text, literal(ts, props.get('testID')) ?? tag);
      }
    }
    ts.forEachChild(node, visit);
  }
  visit(boundary);
  return new Map([...sheets].flatMap(([state, name]) => {
    const setter = setters.get(state);
    return setter ? [[setter, name] as const] : [];
  }));
}

export function isSheet(tag: string): boolean {
  return /(?:Sheet|Dialog|Modal)$/.test(tag);
}

export function isSkinControl(ts: Compiler, tag: ts.JsxTagNameExpression, name: string, declaration: Declaration): boolean {
  if (!ts.isIdentifier(tag)) return false;
  const file = tag.getSourceFile();
  const binding = declaration(tag);
  if (binding?.getSourceFile() === file && !ts.isImportSpecifier(binding)) return false;
  return file.statements.some(statement => ts.isImportDeclaration(statement) &&
    ts.isStringLiteral(statement.moduleSpecifier) && statement.moduleSpecifier.text === '@lib/skin/ui' &&
    statement.importClause?.namedBindings && ts.isNamedImports(statement.importClause.namedBindings) &&
    statement.importClause.namedBindings.elements.some(specifier =>
      specifier.name.text === tag.text && (specifier.propertyName ?? specifier.name).text === name));
}

function dismissOwner(ts: Compiler, callee: ts.Expression, declaration: Declaration): ts.JsxOpeningElement | undefined {
  if (!ts.isIdentifier(callee)) return;
  const binding = declaration(callee);
  if (!binding || !ts.isParameter(binding) || binding.initializer || binding.dotDotDotToken) return;
  const render = binding.parent;
  if ((!ts.isArrowFunction(render) && !ts.isFunctionExpression(render)) || render.parameters[0] !== binding) return;
  const child = render.parent;
  if (!ts.isJsxExpression(child) || !ts.isJsxElement(child.parent)) return;
  const opening = child.parent.openingElement;
  if (isSkinControl(ts, opening.tagName, 'BottomSheet', declaration)) return opening;
}

function declaredRouteHelper(ts: Compiler, expression: ts.Expression, declaration: Declaration,
                             name: string, file = 'useRouteAction.ts'): ts.FunctionDeclaration | undefined {
  const binding = declaration(expression);
  if (binding && ts.isFunctionDeclaration(binding) && binding.name?.text === name &&
      binding.getSourceFile().fileName.endsWith(`/features/leetcode/ui/${file}`)) return binding;
}

function routeGateMethod(ts: Compiler, expression: ts.Node, declaration: Declaration): 'leave' | 'pushRoute' | undefined {
  if (!ts.isIdentifier(expression)) return;
  const binding = declaration(expression);
  if (!binding) return;
  const property = ts.isBindingElement(binding) && ts.isObjectBindingPattern(binding.parent) && !binding.initializer
    ? binding.propertyName ?? binding.name : undefined;
  const owner = property ? binding.parent.parent : binding;
  if (!ts.isVariableDeclaration(owner) || !ts.isVariableDeclarationList(owner.parent) ||
      !(owner.parent.flags & ts.NodeFlags.Const) || !owner.initializer || !ts.isCallExpression(owner.initializer)) return;
  if (!property && declaredRouteHelper(ts, owner.initializer.expression, declaration, 'useRouteAction')) return 'leave';
  if (property && ts.isIdentifier(property) && (property.text === 'leave' || property.text === 'pushRoute') &&
      declaredRouteHelper(ts, owner.initializer.expression, declaration, 'useRouteNavigation')) return property.text;
}

type ForwardedBinding = ts.StringLiteralLike | ts.PropertyAccessExpression;
type LiteralBindings = ReadonlyMap<ts.Node, ForwardedBinding>;

function literalArgument(ts: Compiler, expression: ts.Node | undefined, declaration: Declaration,
                         bindings: LiteralBindings): ts.StringLiteralLike | undefined {
  const node = unwrap(ts, expression);
  if (!node) return undefined;
  if (ts.isStringLiteralLike(node)) return node;
  const binding = ts.isIdentifier(node) ? declaration(node) : undefined;
  const resolved = binding && bindings.get(binding);
  return resolved && ts.isStringLiteralLike(resolved) ? resolved : undefined;
}

function forwardedArgument(ts: Compiler, expression: ts.Node | undefined, declaration: Declaration,
                           bindings: LiteralBindings, isSource: SourceFilter): ForwardedBinding | undefined {
  const node = unwrap(ts, expression);
  if (!node) return undefined;
  if (ts.isStringLiteralLike(node)) return node;
  if (ts.isPropertyAccessExpression(node) && readonlyMapRows(ts, node, declaration, isSource).length) return node;
  const binding = ts.isIdentifier(node) ? declaration(node) : undefined;
  return binding && bindings.get(binding);
}

function knownStringGuard(ts: Compiler, expression: ts.Node, declaration: Declaration,
                          bindings: LiteralBindings, navigation: boolean): boolean | undefined {
  const node = unwrap(ts, expression);
  if (!node || !ts.isBinaryExpression(node)) return undefined;
  const { kind } = node.operatorToken;
  if (kind !== ts.SyntaxKind.EqualsEqualsEqualsToken && kind !== ts.SyntaxKind.ExclamationEqualsEqualsToken) return undefined;
  const left = literalArgument(ts, node.left, declaration, bindings);
  const right = literalArgument(ts, node.right, declaration, bindings);
  if (left && right && (navigation || (left.text.startsWith('/') && right.text.startsWith('/')))) {
    return kind === ts.SyntaxKind.EqualsEqualsEqualsToken ? left.text === right.text : left.text !== right.text;
  }
}

function writtenBindings(ts: Compiler, node: ts.Node, declaration: Declaration): Set<ts.Node> {
  const written = new Set<ts.Node>();
  function collect(target: ts.Node): void {
    if (ts.isIdentifier(target)) {
      const binding = declaration(target);
      if (binding) written.add(binding);
    } else {
      ts.forEachChild(target, collect);
    }
  }
  function visit(child: ts.Node): void {
    if (ts.isBinaryExpression(child) && child.operatorToken.kind >= ts.SyntaxKind.FirstAssignment &&
        child.operatorToken.kind <= ts.SyntaxKind.LastAssignment) collect(child.left);
    if ((ts.isPrefixUnaryExpression(child) || ts.isPostfixUnaryExpression(child)) &&
        (child.operator === ts.SyntaxKind.PlusPlusToken || child.operator === ts.SyntaxKind.MinusMinusToken)) {
      collect(child.operand);
    }
    if (ts.isForInStatement(child) || ts.isForOfStatement(child)) collect(child.initializer);
    ts.forEachChild(child, visit);
  }
  visit(node);
  return written;
}

const CONTINUATIONS = new Map([
  ['then', ['fulfilled', 'rejected']], ['catch', ['rejected']], ['finally', ['settled']],
]);
const FOCUSED: Condition = { expression: 'focused screen can start a navigation action', when: true };

function optionalAccess(ts: Compiler, node: ts.Expression): boolean {
  return ts.isPropertyAccessExpression(node) && Boolean(node.questionDotToken);
}

/** `guards` and that whatever makes this call optional is there. */
function callGuards(ts: Compiler, call: ts.CallExpression, runtime: Effect | undefined, guards: Condition[]): Condition[] {
  const callee = call.expression;
  const request = runtime?.browserRequest ?? runtime?.terminalRequest;
  const needsReceiver = request?.requiresConnection || (runtime?.abortRequest && optionalAccess(ts, callee));
  if (needsReceiver && ts.isPropertyAccessExpression(callee)) {
    return [...guards, { expression: callee.expression.getText(), when: true }];
  }
  return call.questionDotToken || optionalAccess(ts, callee) ? [...guards, { expression: callee.getText(), when: true }] : guards;
}

export function handlerActions(ts: Compiler, handler: ts.Node, sheets: ReadonlyMap<string, string>,
                               declaration: Declaration, isSource: SourceFilter, event: string, {
                                 inputChoices, returnedHandler, promise, isQueryRefetch, runtimeEffect, isUseRef, followSetterAliases = true,
                               }: {
                                 inputChoices?: readonly string[];
                                 returnedHandler?: (access: ts.PropertyAccessExpression | ts.Identifier) => ts.Node | undefined;
                                 promise?: (node: ts.Expression) => boolean;
                                 isQueryRefetch?: (node: ts.Node) => boolean;
                                 runtimeEffect?: (node: ts.CallExpression | ts.PropertyAccessExpression) => Effect | undefined;
                                 isUseRef?: (expression: ts.Expression) => boolean;
                                 followSetterAliases?: boolean;
                               } = {}): Effect[] {
  const actions: Effect[] = [];
  const active = new Set<ts.Node>();
  const continuationGuards = new Set<Condition>();
  const routeGateGuards = new Set<Condition>();
  function reachedGuards(node: ts.Node, boundary: ts.Node, guards: Condition[], bindings: LiteralBindings,
                         navigation: boolean): Condition[] | undefined {
    const context = [...guards];
    if (!ts.isBinaryExpression(node) && !ts.isCallExpression(node)) return context;
    for (const { expression, when } of guardContext(ts, node, boundary).branches ?? []) {
      const known = knownStringGuard(ts, expression, declaration, bindings, navigation);
      if (known === undefined) context.push({ expression: expression.getText(), when });
      else if (known !== when) return undefined;
    }
    return context;
  }
  function assignment(node: ts.BinaryExpression, guards: Condition[]): void {
    const stateEffect = animatedWrite(ts, node, declaration);
    if (stateEffect) actions.push({ kind: 'state-write', stateEffect, guards });
    const ref = refWrite(ts, node, declaration, isUseRef);
    if (ref) actions.push({ kind: 'ref-write', stateEffect: ref, guards });
  }
  function gatedRoute(node: ts.CallExpression, guards: Condition[], bindings: LiteralBindings): boolean {
    const method = routeGateMethod(ts, node.expression, declaration);
    const target = node.arguments[0];
    if (method === 'leave' && target && !node.questionDotToken) {
      const guard = { ...FOCUSED };
      routeGateGuards.add(guard);
      inspect(target, [...guards, guard], bindings);
      return true;
    }
    if (method === 'pushRoute') {
      actions.push({ kind: 'push', argument: target, guards: [...guards, { ...FOCUSED }] });
      return true;
    }
    if (!target || !declaredRouteHelper(ts, node.expression, declaration, 'backOrReplace')) return false;
    actions.push({ kind: 'back', guards: [...guards, { expression: 'router.canGoBack()', when: true }] });
    actions.push({ kind: 'replace', argument: target, guards: [...guards, { expression: 'router.canGoBack()', when: false }] });
    return true;
  }
  function sheetDismissal(node: ts.CallExpression, guards: Condition[], bindings: LiteralBindings): boolean {
    const sheet = dismissOwner(ts, node.expression, declaration);
    const arg = unwrap(ts, node.arguments[0]);
    if (!sheet || node.questionDotToken || node.arguments.length > 1 ||
        (arg && !ts.isIdentifier(arg) && !ts.isArrowFunction(arg) && !ts.isFunctionExpression(arg))) return false;
    const after = arg && !(ts.isIdentifier(arg) && arg.text === 'undefined' && !declaration(arg)) ? arg : undefined;
    const onClose = properties(ts, sheet).get('onClose');
    actions.push({ kind: 'sheet-dismiss', guards,
      sheetDismiss: { expression: node.getText(), callback: after ? 'after' : 'onClose' } });
    const completed = [...guards, { expression: 'sheet dismissal completed', when: true }];
    inspect(after ?? onClose, completed, bindings);
    if (after) inspect(onClose, [...completed, { expression: 'skin runs onClose with the supplied callback', when: true }], bindings);
    return true;
  }
  function stateWrites(node: ts.CallExpression, navigation: Effect | null, bindings: LiteralBindings, input?: StateInput) {
    const setsSheet = navigation?.kind === 'sheet-open' || navigation?.kind === 'sheet-close';
    const local = !navigation || setsSheet ? localWrite(ts, node.expression, declaration,
      literalArgument(ts, node.arguments[0], declaration, bindings) ?? node.arguments[0], input, followSetterAliases) : undefined;
    if (local) return [local];
    return navigation ? [] : zustandWrites(ts, node.expression, declaration, node.arguments);
  }
  function navigate(node: ts.CallExpression, navigation: Effect, guards: Condition[], bindings: LiteralBindings): void {
    const callee = node.expression;
    actions.push({
      ...navigation, argument: forwardedArgument(ts, navigation.argument, declaration, bindings, isSource) ?? navigation.argument,
      guards: ts.isPropertyAccessExpression(callee) && callee.questionDotToken
        ? [...guards, { expression: callee.expression.getText(), when: true }] : guards,
    });
  }
  function followCall(node: ts.CallExpression, context: Condition[], bindings: LiteralBindings): void {
    const callee = node.expression;
    const runtime = runtimeEffect?.(node);
    const guards = callGuards(ts, node, runtime, context);
    if (runtime) {
      actions.push({ ...runtime, guards });
      return;
    }
    if (isQueryRefetch?.(callee)) {
      actions.push({ kind: 'query-refetch', queryRefetch: callee.getText(), guards });
      return;
    }
    const access = ts.isPropertyAccessExpression(callee) ? callee : undefined;
    const resolved = ts.isIdentifier(callee) ? callee : access && returnedHandler?.(access);
    if (resolved && isSource(resolved)) {
      inspect(resolved, guards, bindings, node.arguments.map(arg => forwardedArgument(ts, arg, declaration, bindings, isSource)));
      return;
    }
    const stages = access && CONTINUATIONS.get(access.name.text);
    if (!access || !stages || !promise?.(access.expression)) return;
    for (const [index, stage] of stages.entries()) {
      const guard = { expression: `${access.expression.getText()} ${stage}`, when: true };
      continuationGuards.add(guard);
      inspect(node.arguments[index], [...guards, guard], bindings);
    }
  }
  function visit(node: ts.Node, boundary: ts.Node, guards: Condition[], bindings: LiteralBindings, input?: StateInput): void {
    if (ts.isFunctionLike(node) && node !== boundary) return;
    const navigation = ts.isCallExpression(node) ? callAction(ts, node, sheets, declaration) : null;
    const context = reachedGuards(node, boundary, guards, bindings, navigation !== null);
    if (!context) return;
    if (ts.isBinaryExpression(node)) assignment(node, context);
    if (ts.isCallExpression(node)) {
      if (gatedRoute(node, context, bindings) || sheetDismissal(node, context, bindings)) return;
      const writes = stateWrites(node, navigation, bindings, input);
      if (navigation) navigate(node, navigation, context, bindings);
      for (const stateEffect of writes) actions.push({ kind: 'state-write', stateEffect, guards: context });
      if (!navigation && !writes.length) followCall(node, context, bindings);
    }
    const nestedGuards = ts.isCatchClause(node) ? [...guards, { expression: 'An exception was thrown', when: true }] : guards;
    ts.forEachChild(node, child => visit(child, boundary, nestedGuards, bindings, input));
  }
  function inspect(expression: ts.Node | undefined, guards: Condition[], inherited: LiteralBindings,
                   passed: readonly (ForwardedBinding | undefined)[] = [], options?: readonly string[]): void {
    const node = unwrap(ts, expression);
    if (!node || active.has(node)) return;
    active.add(node);
    try {
      inspectNode(node, guards, inherited, passed, options);
    } finally {
      active.delete(node);
    }
  }
  function inspectReference(node: ts.Identifier | ts.PropertyAccessExpression, guards: Condition[], inherited: LiteralBindings,
                            passed: readonly (ForwardedBinding | undefined)[], options?: readonly string[]): void {
    if (isQueryRefetch?.(node)) {
      actions.push({ kind: 'query-refetch', queryRefetch: node.getText(), guards });
      return;
    }
    const runtime = ts.isPropertyAccessExpression(node) ? runtimeEffect?.(node) : undefined;
    if (runtime) {
      actions.push({ ...runtime, guards });
      return;
    }
    const local = INPUT_EVENTS.has(event) ? localWrite(ts, node, declaration, undefined,
      options ? { values: options } : undefined, followSetterAliases) : undefined;
    if (local && event === 'onSelect') {
      actions.push({ kind: 'state-write', stateEffect: local, guards, fromSelectionInput: true });
      return;
    }
    const stateEffects = local ? [local] : zustandWrites(ts, node, declaration);
    for (const stateEffect of stateEffects) actions.push({ kind: 'state-write', stateEffect, guards });
    if (stateEffects.length) return;
    const resolved = returnedHandler?.(node) ?? declaration(node);
    if (resolved && isSource(resolved)) inspect(resolved, guards, inherited, passed, options);
  }
  function inspectBody(node: ts.Node, guards: Condition[], inherited: LiteralBindings,
                       passed: readonly (ForwardedBinding | undefined)[], options?: readonly string[]): void {
    const parameters = ts.isFunctionLike(node) ? node.parameters : undefined;
    const written = parameters && (options || passed.some(Boolean)) ? writtenBindings(ts, node, declaration) : new Set<ts.Node>();
    const bindings = new Map(inherited);
    parameters?.forEach((parameter, index) => {
      const value = passed[index];
      if (value && !written.has(parameter) && ts.isIdentifier(parameter.name)) bindings.set(parameter, value);
    });
    const parameter = parameters?.[0];
    const input = options && parameter && ts.isIdentifier(parameter.name) && !written.has(parameter)
      ? { values: options, source: parameter } : undefined;
    visit(node, node, guards, bindings, input);
  }
  function inspectNode(node: ts.Node, guards: Condition[], inherited: LiteralBindings,
                       passed: readonly (ForwardedBinding | undefined)[], options?: readonly string[]): void {
    if (ts.isIdentifier(node) || ts.isPropertyAccessExpression(node)) {
      inspectReference(node, guards, inherited, passed, options);
    } else if (ts.isConditionalExpression(node) &&
               (withoutValue(ts, node.whenTrue, declaration) || withoutValue(ts, node.whenFalse, declaration))) {
      for (const [when, branch] of [[true, node.whenTrue], [false, node.whenFalse]] as const) {
        if (withoutValue(ts, branch, declaration)) continue;
        const first = actions.length;
        inspect(branch, [...guards, { expression: node.condition.getText(), when }], inherited, passed, options);
        for (const action of actions.slice(first)) action.afterOptionalHandler = true;
      }
    } else if (ts.isVariableDeclaration(node)) {
      inspect(node.initializer, guards, inherited, passed, options);
    } else if (ts.isCallExpression(node) && /(?:^|\.)useCallback$/.test(node.expression.getText())) {
      inspect(node.arguments[0], guards, inherited, passed, options);
    } else if (ts.isCallExpression(node)) {
      const overlay = declaredRouteHelper(ts, node.expression, declaration, 'useDismissOverlayRoute', 'dismissOverlayRoute.ts');
      const returned = overlay?.body?.statements.find(ts.isReturnStatement)?.expression;
      if (returned) inspect(returned, guards, inherited, passed, options);
      else visit(node, node, guards, inherited);
    } else {
      inspectBody(node, guards, inherited, passed, options);
    }
  }
  inspect(handler, [], new Map(), [], inputChoices);
  return actions.map(action => ({
    ...action,
    ...(action.guards?.some(guard => continuationGuards.has(guard)) ? { afterPromise: true } : {}),
    ...(action.guards?.some(guard => routeGateGuards.has(guard)) ? { afterRouteGate: true } : {}),
  }));
}

function pathnameArgument(ts: Compiler, arg: ts.Node): ts.Node | undefined {
  return ts.isObjectLiteralExpression(arg)
    ? arg.properties.filter(ts.isPropertyAssignment).find(prop => prop.name.getText() === 'pathname')?.initializer
    : arg;
}

function routeReturns(ts: Compiler, body: ts.Block): ts.ReturnStatement[] {
  const returns: ts.ReturnStatement[] = [];
  function collect(child: ts.Node): void {
    if (ts.isFunctionLike(child)) return;
    if (ts.isReturnStatement(child)) returns.push(child);
    ts.forEachChild(child, collect);
  }
  collect(body);
  return returns;
}

function syncFunction(ts: Compiler, node: ts.Node | undefined):
  ts.ArrowFunction | ts.FunctionExpression | ts.FunctionDeclaration | undefined {
  if (!node || (!ts.isArrowFunction(node) && !ts.isFunctionExpression(node) && !ts.isFunctionDeclaration(node))) return undefined;
  return node.modifiers?.some(modifier => modifier.kind === ts.SyntaxKind.AsyncKeyword) ? undefined : node;
}

function routeExpression(ts: Compiler, input: ts.Node | undefined, declaration: Declaration, isSource: SourceFilter,
                         seen = new Set<ts.Node>()): ts.Node | undefined {
  const node = unwrap(ts, input);
  if (!node || seen.has(node)) return node;
  const isCall = ts.isCallExpression(node);
  const binding = declaration(isCall ? node.expression : node);
  if (!binding || !isSource(binding)) return node;
  if (!isCall && ts.isStringLiteralLike(binding)) return binding;
  const next = new Set([...seen, node, binding]);
  let value = binding;
  const initializer = constInitializer(ts, binding);
  if (initializer) {
    value = routeExpression(ts, initializer, declaration, isSource, next) ?? binding;
    if (!isCall) return value;
  }
  const body = isCall ? syncFunction(ts, value)?.body : undefined;
  if (!body) return node;
  if (!ts.isBlock(body)) return routeExpression(ts, body, declaration, isSource, next);
  const returns = routeReturns(ts, body);
  return returns.length === 1 && returns[0].expression
    ? routeExpression(ts, returns[0].expression, declaration, isSource, next)
    : node;
}

function guardedRouteReturns(ts: Compiler, call: ts.CallExpression, declaration: Declaration, isSource: SourceFilter):
  { expression: ts.Expression; guards: Condition[] }[] {
  const binding = declaration(call.expression);
  if (!binding || !isSource(binding)) return [];
  const builder = syncFunction(ts, unwrap(ts, constInitializer(ts, binding)) ?? binding);
  const body = builder?.body;
  if (!body || !ts.isBlock(body) || !exits(ts, body)) return [];
  const returns = routeReturns(ts, body);
  const alternatives: { expression: ts.Expression; guards: Condition[] }[] = [];
  for (const result of returns) {
    if (!result.expression) return [];
    for (let parent = result.parent; parent !== body; parent = parent.parent) {
      if (!ts.isBlock(parent) && !ts.isIfStatement(parent)) return [];
    }
    alternatives.push({ expression: result.expression, guards: guardContext(ts, result, builder).guards });
  }
  return alternatives.length > 1 ? alternatives : [];
}

/** The route a template starts with, when all it adds is a query. */
function queriedRoute(ts: Compiler, expression: ts.TemplateExpression, declaration: Declaration,
                      isSource: SourceFilter): ts.Node | undefined {
  const first = expression.templateSpans[0];
  if (expression.head.text || !first || !/^[?#]/.test(first.literal.text)) return undefined;
  const prefix = routeExpression(ts, first.expression, declaration, isSource);
  if (!prefix || prefix === expression) return undefined;
  const isRoute = ts.isStringLiteralLike(prefix) || (ts.isTemplateExpression(prefix) && prefix.head.text.startsWith('/'));
  return isRoute ? prefix : undefined;
}

/** The segments of a template's path, null for one that is filled in; undefined when a value covers only part of a segment. */
function pathSegments(expression: ts.TemplateExpression): (string | null)[] | undefined {
  const pieces = [expression.head.text, ...expression.templateSpans.map(span => span.literal.text)];
  const marker = '\u0000';
  const path = pieces.join(marker).split(/[?#]/, 1)[0].replace(/\/+$/, '');
  if (!path.startsWith('/') || path.startsWith('//') || pieces.some(piece => piece.includes(marker))) return undefined;
  const segments = path.slice(1).split('/');
  if (!segments.every(segment => segment === marker || (segment && !segment.includes(marker)))) return undefined;
  return segments.map(segment => segment === marker ? null : segment);
}

function targetOf(ts: Compiler, action: Effect, declaration: Declaration, isSource: SourceFilter,
                  original?: ts.Node): {
  target: string | null; targetExpression?: string; targetSegments?: (string | null)[]; externalHost?: string;
} {
  if (action.target !== undefined) return { target: action.target };
  const arg = unwrap(ts, action.argument);
  if (!arg) return { target: null };
  const pathname = pathnameArgument(ts, arg);
  const target = literal(ts, pathname);
  if (target !== null) {
    const externalHost = webHost(target);
    return { target, ...(externalHost ? { externalHost } : {}) };
  }
  const expression = unwrap(ts, pathname);
  const targetExpression = (original ?? arg).getText();
  if (!expression || !ts.isTemplateExpression(expression)) return { target, targetExpression };
  const url = constantString(ts, expression, declaration, isSource);
  const exactHost = url && webHost(url);
  if (exactHost) return { target: url, externalHost: exactHost };
  const externalHost = templateHost(ts, expression, declaration, isSource);
  if (externalHost) return { target, targetExpression, externalHost };
  const prefix = queriedRoute(ts, expression, declaration, isSource);
  if (prefix) return targetOf(ts, { ...action, argument: prefix }, declaration, isSource, original ?? arg);
  const targetSegments = pathSegments(expression);
  return { target, targetExpression, ...(targetSegments ? { targetSegments } : {}) };
}

export function webHost(text: string, complete = true): string | undefined {
  const match = /^https?:\/\/([a-z0-9.-]+(?::[0-9]+)?)([/?#]|$)/i.exec(text);
  return match && (complete || match[2]) ? match[1].toLowerCase() : undefined;
}

function constantString(ts: Compiler, expression: ts.Node, declaration: Declaration, isSource: SourceFilter,
                        seen = new Set<ts.Node>()): string | undefined {
  const node = unwrap(ts, expression);
  if (!node || seen.has(node)) return undefined;
  if (ts.isStringLiteralLike(node)) return node.text;
  const next = new Set([...seen, node]);
  if (ts.isIdentifier(node)) {
    const binding = declaration(node);
    const initializer = binding && isSource(binding) ? constInitializer(ts, binding) : undefined;
    return initializer && constantString(ts, initializer, declaration, isSource, next);
  }
  if (!ts.isTemplateExpression(node)) return undefined;
  let value = node.head.text;
  for (const span of node.templateSpans) {
    const part = constantString(ts, span.expression, declaration, isSource, next);
    if (part === undefined) return undefined;
    value += part + span.literal.text;
  }
  return value;
}

function templateHost(ts: Compiler, expression: ts.TemplateExpression, declaration: Declaration, isSource: SourceFilter,
                      seen = new Set<ts.Node>()): string | undefined {
  if (seen.has(expression)) return undefined;
  if (expression.head.text) return webHost(expression.head.text, false);
  const first = expression.templateSpans[0];
  if (!first) return undefined;
  const prefix = routeExpression(ts, first.expression, declaration, isSource);
  if (prefix && ts.isStringLiteralLike(prefix)) return webHost(prefix.text + first.literal.text, false);
  if (prefix && ts.isTemplateExpression(prefix)) {
    return templateHost(ts, prefix, declaration, isSource, new Set([...seen, expression]));
  }
}

type MappedRow = { parameter: ts.ParameterDeclaration; fields: ReadonlyMap<string, string>; target: string };

/** The parameter whose field `expression` reads and the list it is an item of, inside `list.map(item => …)`. */
function mappedItem(ts: Compiler, expression: ts.PropertyAccessExpression, declaration: Declaration):
  { parameter: ts.ParameterDeclaration; list: ts.Node | undefined } | undefined {
  if (!ts.isIdentifier(expression.expression)) return undefined;
  const parameter = declaration(expression.expression);
  if (!parameter || !ts.isParameter(parameter) || !ts.isIdentifier(parameter.name)) return undefined;
  const callback = parameter.parent;
  const call = callback.parent;
  if (!ts.isCallExpression(call) || call.arguments[0] !== callback || callback.parameters[0] !== parameter ||
      !ts.isPropertyAccessExpression(call.expression) || call.expression.name.text !== 'map') return undefined;
  return { parameter, list: declaration(call.expression.expression) };
}

function readonlyElements(ts: Compiler, table: ts.Node): readonly ts.Expression[] {
  let assertion = constInitializer(ts, table);
  while (assertion && (ts.isSatisfiesExpression(assertion) || ts.isParenthesizedExpression(assertion))) {
    assertion = assertion.expression;
  }
  return assertion && ts.isAsExpression(assertion) && assertion.type.getText() === 'const' &&
    ts.isArrayLiteralExpression(assertion.expression) ? assertion.expression.elements : [];
}

function rowFields(ts: Compiler, element: ts.Expression): Map<string, string> | undefined {
  if (!ts.isObjectLiteralExpression(element)) return undefined;
  const fields = new Map<string, string>();
  for (const property of element.properties) {
    if (!ts.isPropertyAssignment(property) || !ts.isIdentifier(property.name) || fields.has(property.name.text)) return undefined;
    const value = literal(ts, property.initializer);
    if (value !== null) fields.set(property.name.text, value);
  }
  return fields;
}

function readonlyMapRows(ts: Compiler, expression: ts.Node, declaration: Declaration, isSource: SourceFilter): MappedRow[] {
  const item = ts.isPropertyAccessExpression(expression) ? mappedItem(ts, expression, declaration) : undefined;
  if (!ts.isPropertyAccessExpression(expression) || !item?.list || !isSource(item.list)) return [];
  const rows: MappedRow[] = [];
  const destinations = new Set<string>();
  for (const element of readonlyElements(ts, item.list)) {
    const fields = rowFields(ts, element);
    const path = fields?.get(expression.name.text);
    if (!fields || !path || (!/^\/(?!\/)/.test(path) && !webHost(path)) || destinations.has(path)) return [];
    destinations.add(path);
    rows.push({ parameter: item.parameter, fields, target: path });
  }
  return rows;
}

export function mappedSelector(ts: Compiler, props: Props, row: MappedRow, declaration: Declaration): Selector | null {
  function value(input: ts.Node | undefined): string | null {
    const node = unwrap(ts, input);
    if (!node) return null;
    if (ts.isPropertyAccessExpression(node) && declaration(node.expression) === row.parameter) {
      return row.fields.get(node.name.text) ?? null;
    }
    if (ts.isConditionalExpression(node)) {
      const condition = unwrap(ts, node.condition);
      if (!condition || !ts.isBinaryExpression(condition) ||
          condition.operatorToken.kind !== ts.SyntaxKind.EqualsEqualsEqualsToken) return null;
      const left = value(condition.left);
      const right = value(condition.right);
      return left === null || right === null ? null : value(left === right ? node.whenTrue : node.whenFalse);
    }
    if (ts.isTemplateExpression(node)) {
      let text = node.head.text;
      for (const span of node.templateSpans) {
        const part = value(span.expression);
        if (part === null) return null;
        text += part + span.literal.text;
      }
      return text;
    }
    return literal(ts, node);
  }
  const testId = value(props.get('testID'));
  if (testId) return { strategy: 'id', value: testId };
  const textLabel = value(props.get('accessibilityLabel')) ?? value(props.get('label'));
  return textLabel ? { strategy: 'text', value: textLabel } : null;
}

export function targetAlternatives(ts: Compiler, effect: Effect, declaration: Declaration, isSource: SourceFilter): {
  destination: ReturnType<typeof targetOf>; conditions: Condition[];
  mappedRow?: MappedRow;
}[] {
  const original = unwrap(ts, effect.argument);
  const arg = routeExpression(ts, original, declaration, isSource);
  const forwarded = original !== arg ? original : undefined;
  const pathname = arg && unwrap(ts, pathnameArgument(ts, arg));
  if (effect.target !== undefined || !arg || !pathname) {
    return [{ destination: targetOf(ts, effect, declaration, isSource), conditions: [] }];
  }
  function expand(arg: ts.Node, conditions: Condition[], visited: Set<ts.Node>): ReturnType<typeof targetAlternatives> {
    const branch = routeExpression(ts, arg, declaration, isSource);
    if (branch && visited.has(branch)) {
      return [{ destination: { target: null, targetExpression: arg.getText() }, conditions }];
    }
    if (branch && ts.isCallExpression(branch)) {
      const returns = guardedRouteReturns(ts, branch, declaration, isSource);
      if (returns.length) {
        const next = new Set([...visited, branch]);
        return returns.flatMap(({ expression, guards }) => expand(expression, [...conditions, ...guards], next));
      }
    }
    if (branch && ts.isPropertyAccessExpression(branch)) {
      const rows = readonlyMapRows(ts, branch, declaration, isSource);
      if (rows.length) return rows.map(mappedRow => {
        const { target } = mappedRow;
        const externalHost = webHost(target);
        const expression = `${branch.getText()} === ${JSON.stringify(target)}`;
        return { mappedRow, destination: { target, ...(externalHost ? { externalHost } : {}) },
          conditions: [...conditions, { expression, when: true }] };
      });
    }
    if (!branch || !ts.isConditionalExpression(branch)) {
      return [{ destination: targetOf(ts, { ...effect, argument: branch ?? arg }, declaration, isSource,
        forwarded), conditions }];
    }
    const next = new Set([...visited, branch]);
    const expression = branch.condition.getText();
    return [
      ...expand(branch.whenTrue, [...conditions, { expression, when: true }], next),
      ...expand(branch.whenFalse, [...conditions, { expression, when: false }], next),
    ];
  }
  return expand(pathname, [], new Set());
}

type Gesture = {
  kind: string;
  expression: string;
  callbacks: { event: string; handler: ts.Node }[];
  guards: Condition[];
};
const GESTURES = new Set(['Pan', 'Tap', 'LongPress', 'Pinch', 'Rotation', 'Fling', 'Hover']);
const COMPOSERS = new Set(['Race', 'Simultaneous', 'Exclusive']);
const GESTURE_CALLBACKS = new Set(['onBegin', 'onStart', 'onUpdate', 'onChange', 'onEnd', 'onFinalize']);

export function gestures(ts: Compiler, expression: ts.Node, declaration: Declaration, seen = new Set<ts.Node>()): Gesture[] {
  const node = unwrap(ts, expression);
  if (!node || seen.has(node)) return [];
  const visited = new Set([...seen, node]);
  if (ts.isIdentifier(node)) {
    const binding = declaration(node);
    return binding && ts.isVariableDeclaration(binding) && binding.initializer
      ? gestures(ts, binding.initializer, declaration, visited) : [];
  }
  if (!ts.isCallExpression(node) || !ts.isPropertyAccessExpression(node.expression)) return [];
  const member = node.expression;
  const name = member.name.text;
  const receiver = member.expression;
  if (receiver.getText() === 'Gesture') {
    if (COMPOSERS.has(name)) return node.arguments.flatMap(argument => gestures(ts, argument, declaration, visited));
    return GESTURES.has(name) ? [{ kind: name, expression: node.getText(), callbacks: [], guards: [] }] : [];
  }
  const builders = gestures(ts, receiver, declaration, visited);
  const argument = node.arguments[0];
  if (!argument) return builders;
  if (GESTURE_CALLBACKS.has(name)) return builders.map(builder => ({
    ...builder, callbacks: [...builder.callbacks, { event: name, handler: argument }],
  }));
  if (name === 'enabled') return builders.map(builder => ({
    ...builder, guards: [...builder.guards, { expression: argument.getText(), when: true }],
  }));
  return builders;
}
