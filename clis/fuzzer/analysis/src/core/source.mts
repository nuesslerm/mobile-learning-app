import { createHash } from 'node:crypto';
import type * as ts from 'typescript';

export type Compiler = typeof ts;
export type Declaration = (node: ts.Node) => ts.Node | undefined;
export type SourceFilter = (node: ts.Node) => boolean;
export type Condition = { expression: string; when: boolean };
export type GuardContext = { guards: Condition[]; repeated: boolean };
export type Props = ReadonlyMap<string, ts.Node | undefined>;
export type Selector = { strategy: 'id' | 'text'; value?: string; expression?: string };
export type Effect = {
  kind: string;
  argument?: ts.Node;
  target?: string;
  guards?: Condition[];
  handlerExpression?: string;
};

export function unwrap(ts: Compiler, node: ts.Node | undefined): ts.Node | undefined {
  while (node && (ts.isAsExpression(node) || ts.isSatisfiesExpression(node) ||
                 ts.isParenthesizedExpression(node) || ts.isNonNullExpression(node))) {
    node = node.expression;
  }
  return node;
}

export function literal(ts: Compiler, node: ts.Node | undefined): string | null {
  node = unwrap(ts, node);
  return node && ts.isStringLiteralLike(node) ? node.text : null;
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

export function guardContext(ts: Compiler, node: ts.Node, boundary: ts.Node | null): GuardContext {
  const guards = [];
  let repeated = false;
  for (let child = node; child.parent && child !== boundary; child = child.parent) {
    const parent = child.parent;
    if (ts.isIfStatement(parent) || ts.isConditionalExpression(parent)) {
      const condition = ts.isIfStatement(parent) ? parent.expression : parent.condition;
      const positive = ts.isIfStatement(parent) ? parent.thenStatement : parent.whenTrue;
      const negative = ts.isIfStatement(parent) ? parent.elseStatement : parent.whenFalse;
      if (child === positive || child === negative) {
        guards.push({ expression: condition.getText(), when: child === positive });
      }
    }
    if (ts.isBinaryExpression(parent) && child === parent.right &&
        parent.operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken) {
      guards.push({ expression: parent.left.getText(), when: true });
    }
    if (ts.isCallExpression(parent) && ts.isPropertyAccessExpression(parent.expression) &&
        ['map', 'flatMap'].includes(parent.expression.name.text) && parent.arguments.some(argument => argument === child)) {
      repeated = true;
    }
  }
  return { guards: guards.reverse(), repeated };
}

const NAVIGATION_METHODS = new Map([
  ['push', 'push'], ['replace', 'replace'], ['navigate', 'navigate'], ['dismissTo', 'dismiss-to'],
  ['back', 'back'], ['goBack', 'back'], ['dismiss', 'dismiss'], ['openDrawer', 'drawer-open'],
  ['closeDrawer', 'drawer-close'],
]);
const NAVIGATION_HELPERS = new Map([
  ['pushRoute', 'push'], ['backTo', 'back'], ['backOrReplace', 'back'],
]);
export const ACTION_PROPS = ['onPress', 'onSelect', 'onOpen', 'onBack', 'onClose', 'onDismiss', 'onOpenChange'];
export const FALLBACK_KINDS = new Map([
  ['onBack', 'back'], ['onClose', 'close'], ['onDismiss', 'dismiss'], ['onOpen', 'open'],
  ['onOpenChange', 'sheet-visibility'],
]);

function callAction(ts: Compiler, call: ts.CallExpression, sheets: ReadonlyMap<string, string>): Effect | null {
  const callee = unwrap(ts, call.expression);
  if (!callee) return null;
  const arg = call.arguments[0];
  const name = ts.isIdentifier(callee) ? callee.text : ts.isPropertyAccessExpression(callee) ? callee.name.text : undefined;
  if (ts.isPropertyAccessExpression(callee) && /^(?:router|nav|navigation|drawer)$/.test(callee.expression.getText())) {
    if (name === 'dispatch' && arg && ts.isObjectLiteralExpression(arg)) {
      const type = arg.properties.filter(ts.isPropertyAssignment).find(prop => prop.name.getText() === 'type');
      const action = type && literal(ts, type.initializer);
      if (action === 'OPEN_DRAWER' || action === 'CLOSE_DRAWER') {
        return { kind: action === 'OPEN_DRAWER' ? 'drawer-open' : 'drawer-close', target: 'sidebar' };
      }
    }
    const kind = name && NAVIGATION_METHODS.get(name);
    if (kind) return { kind, argument: arg };
  }
  const helper = ts.isIdentifier(callee) && NAVIGATION_HELPERS.get(callee.text);
  if (helper) return { kind: helper, argument: arg };
  const sheet = ts.isIdentifier(callee) && sheets.get(callee.text);
  if (sheet && arg) {
    if (arg.kind === ts.SyntaxKind.TrueKeyword || arg.kind === ts.SyntaxKind.FalseKeyword) {
      return { kind: arg.kind === ts.SyntaxKind.TrueKeyword ? 'sheet-open' : 'sheet-close', target: sheet };
    }
  }
  return null;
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

export function handlerActions(ts: Compiler, handler: ts.Node, sheets: ReadonlyMap<string, string>,
                               declaration: Declaration, isSource: SourceFilter): Effect[] {
  const actions: Effect[] = [];
  const seen = new Set();
  function visit(node: ts.Node, boundary: ts.Node, guards: Condition[]): void {
    if (ts.isFunctionLike(node) && node !== boundary) return;
    if (ts.isCallExpression(node)) {
      const action = callAction(ts, node, sheets);
      if (action) actions.push({ ...action, guards: [...guards, ...guardContext(ts, node, boundary).guards] });
      else if (ts.isIdentifier(node.expression)) {
        inspect(node.expression, [...guards, ...guardContext(ts, node, boundary).guards]);
      }
    }
    ts.forEachChild(node, child => visit(child, boundary, guards));
  }
  function inspect(expression: ts.Node | undefined, guards: Condition[]): void {
    const node = unwrap(ts, expression);
    if (!node || seen.has(node)) return;
    seen.add(node);
    if (ts.isIdentifier(node) || ts.isPropertyAccessExpression(node)) {
      const resolved = declaration(node);
      if (resolved && isSource(resolved)) inspect(resolved, guards);
    } else if (ts.isVariableDeclaration(node)) {
      inspect(node.initializer, guards);
    } else if (ts.isCallExpression(node) && /(?:^|\.)useCallback$/.test(node.expression.getText())) {
      inspect(node.arguments[0], guards);
    } else {
      visit(node, node, guards);
    }
  }
  inspect(handler, []);
  return actions;
}

export function targetOf(ts: Compiler, action: Effect): { target: string | null; targetExpression?: string } {
  if (action.target !== undefined) return { target: action.target };
  const arg = unwrap(ts, action.argument);
  if (!arg) return { target: null };
  const pathname = ts.isObjectLiteralExpression(arg)
    ? arg.properties.filter(ts.isPropertyAssignment).find(prop => prop.name.getText() === 'pathname')?.initializer
    : arg;
  const target = literal(ts, pathname);
  return target === null ? { target: null, targetExpression: arg.getText() } : { target };
}
