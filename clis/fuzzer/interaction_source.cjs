'use strict';

const { createHash } = require('node:crypto');

function unwrap(ts, node) {
  while (node && (ts.isAsExpression(node) || ts.isSatisfiesExpression(node) ||
                 ts.isParenthesizedExpression(node) || ts.isNonNullExpression(node))) {
    node = node.expression;
  }
  return node;
}

function literal(ts, node) {
  node = unwrap(ts, node);
  return node && ts.isStringLiteralLike(node) ? node.text : null;
}

function properties(ts, node) {
  return new Map(node.attributes.properties.filter(ts.isJsxAttribute).map(({ name, initializer }) => [
    name.getText(), initializer && ts.isJsxExpression(initializer) ? initializer.expression : initializer,
  ]));
}

function stableId(parts) {
  return createHash('sha256').update(JSON.stringify(parts)).digest('hex').slice(0, 24);
}

function location(node, relative) {
  const source = node.getSourceFile();
  const point = source.getLineAndCharacterOfPosition(node.getStart());
  return { path: relative(source.fileName), line: point.line + 1, column: point.character + 1 };
}

function selector(ts, props) {
  for (const [prop, strategy] of [['testID', 'id'], ['accessibilityLabel', 'text'], ['aria-label', 'text'], ['label', 'text']]) {
    const node = props.get(prop);
    if (!node) continue;
    const value = literal(ts, node);
    return value === null ? { strategy, expression: node.getText() } : { strategy, value };
  }
  return null;
}

function guardContext(ts, node, boundary) {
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
        ['map', 'flatMap'].includes(parent.expression.name.text) && parent.arguments.includes(child)) {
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
const ACTION_PROPS = ['onPress', 'onSelect', 'onOpen', 'onBack', 'onClose', 'onDismiss', 'onOpenChange'];
const FALLBACK_KINDS = new Map([
  ['onBack', 'back'], ['onClose', 'close'], ['onDismiss', 'dismiss'], ['onOpen', 'open'],
  ['onOpenChange', 'sheet-visibility'],
]);

function callAction(ts, call, sheets) {
  const callee = unwrap(ts, call.expression);
  const arg = call.arguments[0];
  const name = ts.isIdentifier(callee) ? callee.text : callee.name?.text;
  if (ts.isPropertyAccessExpression(callee) && /^(?:router|nav|navigation|drawer)$/.test(callee.expression.getText())) {
    if (name === 'dispatch' && arg && ts.isObjectLiteralExpression(arg)) {
      const type = arg.properties.find(prop => ts.isPropertyAssignment(prop) && prop.name.getText() === 'type');
      const action = type && literal(ts, type.initializer);
      if (action === 'OPEN_DRAWER' || action === 'CLOSE_DRAWER') {
        return { kind: action === 'OPEN_DRAWER' ? 'drawer-open' : 'drawer-close', target: 'sidebar' };
      }
    }
    if (NAVIGATION_METHODS.has(name)) return { kind: NAVIGATION_METHODS.get(name), argument: arg };
  }
  if (ts.isIdentifier(callee) && NAVIGATION_HELPERS.has(name)) {
    return { kind: NAVIGATION_HELPERS.get(name), argument: arg };
  }
  if (ts.isIdentifier(callee) && sheets.has(name) && arg) {
    if (arg.kind === ts.SyntaxKind.TrueKeyword || arg.kind === ts.SyntaxKind.FalseKeyword) {
      return { kind: arg.kind === ts.SyntaxKind.TrueKeyword ? 'sheet-open' : 'sheet-close', target: sheets.get(name) };
    }
  }
  return null;
}

function sheetSetters(ts, boundary) {
  const setters = new Map();
  const sheets = new Map();
  function visit(node) {
    if (ts.isVariableDeclaration(node) && ts.isArrayBindingPattern(node.name) &&
        node.initializer && ts.isCallExpression(unwrap(ts, node.initializer)) &&
        /(?:^|\.)useState$/.test(unwrap(ts, node.initializer).expression.getText())) {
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
  return new Map([...sheets].filter(([state]) => setters.has(state)).map(([state, name]) => [setters.get(state), name]));
}

function isSheet(tag) {
  return /(?:Sheet|Dialog|Modal)$/.test(tag);
}

function handlerActions(ts, handler, sheets, declaration, isSource) {
  const actions = [];
  const seen = new Set();
  function visit(node, boundary, guards) {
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
  function inspect(expression, guards) {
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

function targetOf(ts, action) {
  if (action.target !== undefined) return { target: action.target };
  if (!action.argument) return { target: null };
  const arg = unwrap(ts, action.argument);
  const pathname = ts.isObjectLiteralExpression(arg)
    ? arg.properties.find(prop => ts.isPropertyAssignment(prop) && prop.name.getText() === 'pathname')?.initializer
    : arg;
  const target = literal(ts, pathname);
  return target === null ? { target: null, targetExpression: arg.getText() } : { target };
}

module.exports = {
  ACTION_PROPS, FALLBACK_KINDS, guardContext, handlerActions, isSheet, literal, location, properties,
  selector, sheetSetters, stableId, targetOf, unwrap,
};
