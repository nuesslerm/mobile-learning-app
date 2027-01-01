import type * as ts from 'typescript';
import type { Compiler, ConnectionRequest, Effect } from './source.mts';

type Reader = (call: ts.CallExpression, callee: ts.PropertyAccessExpression) => Effect | undefined;

const TABS = '/features/coding-agent/src/domain/workspaceTabs/tabs.ts';
const CONNECTIONS = '/features/coding-agent/src/state/workspaceTabs';

/** Reads what a call asks of the device, a connection or the editor; undefined for any other call. */
export function runtimeEffects(ts: Compiler, checker: ts.TypeChecker):
  (node: ts.CallExpression | ts.PropertyAccessExpression) => Effect | undefined {
  const importOf = (node: ts.Node) => checker.getSymbolAtLocation(node)?.declarations?.[0];

  function isReactNative(callee: ts.PropertyAccessExpression, name: 'Keyboard' | 'Share'): boolean {
    const imported = importOf(callee.expression);
    if (!imported || !ts.isImportSpecifier(imported) || (imported.propertyName ?? imported.name).text !== name) return false;
    const module = imported.parent.parent.parent.moduleSpecifier;
    return ts.isStringLiteral(module) && module.text === 'react-native';
  }
  function declaredBy(callee: ts.Expression, matches: (member: ts.SignatureDeclaration) => boolean): boolean {
    return checker.getNonNullableType(checker.getTypeAtLocation(callee)).getCallSignatures().some(signature => {
      const member = signature.getDeclaration() as ts.SignatureDeclaration | undefined;
      return member !== undefined && matches(member);
    });
  }
  const isMethodOf = (callee: ts.Expression, interfaceName: string, file: RegExp | string) => declaredBy(callee, member => {
    const { fileName } = member.getSourceFile();
    return ts.isMethodSignature(member) && ts.isInterfaceDeclaration(member.parent) && member.parent.name.text === interfaceName &&
      (typeof file === 'string' ? fileName.endsWith(file) : file.test(fileName));
  });
  const request = (kind: 'browser' | 'terminal', asked: ConnectionRequest): Effect => kind === 'browser'
    ? { kind: 'browser-request', browserRequest: asked } : { kind: 'terminal-request', terminalRequest: asked };

  const abort: Reader = (call, callee) =>
    isMethodOf(callee, 'AbortController', /\/node_modules\/typescript\/lib\/lib\.(?:dom|webworker)\.d\.ts$/)
      ? { kind: 'abort-request', abortRequest: call.getText() } : undefined;

  const reconnect: Reader = (call, callee) => {
    const method = checker.getSymbolAtLocation(callee.name)?.valueDeclaration;
    if (!method || !ts.isMethodDeclaration(method) || !ts.isObjectLiteralExpression(method.parent) ||
        !ts.isReturnStatement(method.parent.parent)) return;
    const file = method.getSourceFile().fileName;
    const kind = (['browser', 'terminal'] as const).find(name => file.endsWith(`${CONNECTIONS}/${name}ConnectionStore.ts`));
    return kind && request(kind, { operation: callee.name.text, expression: call.getText(), requiresConnection: false });
  };

  const openLink: Reader = (call, callee) =>
    call.arguments[0] && isMethodOf(callee, 'ExternalLinksPort', '/features/coding-agent/src/domain/ports.ts')
      ? { kind: 'open-url', argument: call.arguments[0] } : undefined;

  const connection = (kind: 'browser' | 'terminal'): Reader => (call, callee) =>
    isMethodOf(callee, kind === 'browser' ? 'BrowserConnection' : 'TerminalConnection', TABS)
      ? request(kind, { operation: callee.name.text, expression: call.getText(), requiresConnection: Boolean(callee.questionDotToken) })
      : undefined;

  const clipboard = (operation: 'read' | 'write'): Reader => (_call, callee) => {
    const imported = importOf(callee.expression);
    const module = imported && ts.isNamespaceImport(imported) ? imported.parent.parent.moduleSpecifier : undefined;
    const fromClipboard = (module && ts.isStringLiteral(module) && module.text === 'expo-clipboard') ||
      declaredBy(callee, member => ts.isFunctionDeclaration(member) &&
        member.getSourceFile().fileName.includes('/node_modules/expo-clipboard/'));
    return fromClipboard ? { kind: 'clipboard', clipboardEffect: { operation, expression: callee.getText() } } : undefined;
  };

  const editor = (effect: (call: ts.CallExpression, expression: string) => Effect): Reader => (call, callee) => {
    const fromEditorHandle = declaredBy(callee, signature => {
      const member = signature.parent as ts.Node | undefined;
      if (!member || !ts.isPropertySignature(member) || member.name.getText() !== callee.name.text ||
          !member.getSourceFile().fileName.endsWith('/features/leetcode/ui/editor/EditorInput.tsx')) return false;
      for (let cursor: ts.Node | undefined = member.parent; cursor; cursor = cursor.parent) {
        if (ts.isTypeAliasDeclaration(cursor)) return cursor.name.text === 'EditorInputHandle';
      }
      return false;
    });
    return fromEditorHandle ? effect(call, callee.getText()) : undefined;
  };
  const history = (operation: 'undo' | 'redo') =>
    editor((_call, expression) => ({ kind: 'editor-history', editorHistory: { operation, expression } }));

  const readers = new Map<string, Reader>([
    ['abort', abort], ['reconnect', reconnect], ['open', openLink],
    ...['history', 'reload', 'navigate', 'text', 'key'].map(name => [name, connection('browser')] as const),
    ...['write', 'resize'].map(name => [name, connection('terminal')] as const),
    ['getStringAsync', clipboard('read')], ['setStringAsync', clipboard('write')],
    ['undo', history('undo')], ['redo', history('redo')],
    ['insertAtCursor', editor((call, expression) =>
      ({ kind: 'editor-insert', editorInsert: { expression, input: call.arguments[0]?.getText() } }))],
    ['blur', editor((_call, expression) => ({ kind: 'keyboard-dismiss', keyboardDismiss: { surface: 'editor', expression } }))],
  ]);

  return node => {
    const callee = ts.isCallExpression(node) ? node.expression : node;
    if (!ts.isPropertyAccessExpression(callee)) return;
    const operation = callee.name.text;
    const expression = callee.getText();
    if (operation === 'dismiss' && isReactNative(callee, 'Keyboard')) {
      return { kind: 'keyboard-dismiss', keyboardDismiss: { surface: 'native', expression } };
    }
    if (!ts.isCallExpression(node)) return;
    if (operation === 'share' && isReactNative(callee, 'Share')) return { kind: 'share-request', shareRequest: { expression } };
    return readers.get(operation)?.(node, callee);
  };
}
