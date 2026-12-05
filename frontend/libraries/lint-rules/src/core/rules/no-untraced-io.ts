import type { Node } from 'estree';

import type { Rule } from '@/core/rules/index.js';

type Loose = { type: string; [key: string]: unknown };

const BROWSER_STORAGES = new Set(['AsyncStorage', 'localStorage', 'sessionStorage']);

const identifier = (node: Loose | undefined): string | undefined => (node?.type === 'Identifier' && typeof node.name === 'string' ? node.name : undefined);

/** Whether a `createJSONStorage(() => <storage>)` argument hands the storage straight over, bypassing `tracedPort`. */
function handsOverRawStorage(argument: Loose | undefined): boolean {
  if (argument?.type !== 'ArrowFunctionExpression') return false;
  const name = identifier(argument.body as Loose);
  return name !== undefined && BROWSER_STORAGES.has(name);
}

const rule: Rule = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Every request and every persisted write goes through the tracing library, so each is a span: `tracedFetch` instead of fetch, `tracedPort` around a storage given to a persisted store.',
    },
    schema: [],
    messages: {
      untracedFetch: 'A bare `fetch` is an HTTP request with no span. Use `tracedFetch` (or `tracedFetchInternal` for a host of this repo) from `@lib/tracing`.',
      untracedRequest: '`XMLHttpRequest` and `axios` send requests with no span. Use `tracedFetch` from `@lib/tracing`.',
      untracedStorage: 'A persisted store given a raw storage is a data-layer call with no span. Wrap it: `createJSONStorage(() => tracedPort(AsyncStorage, "<store>"))`, with `tracedPort` from `@lib/tracing`.',
    },
  },
  create(context) {
    return {
      CallExpression(node: Node) {
        const call = node as unknown as Loose;
        const callee = identifier(call.callee as Loose);
        if (callee === 'fetch') {
          context.report({ node: node as unknown as { range: [number, number] }, messageId: 'untracedFetch' });
        } else if (callee === 'createJSONStorage' && handsOverRawStorage((call.arguments as Loose[])[0])) {
          context.report({ node: node as unknown as { range: [number, number] }, messageId: 'untracedStorage' });
        }
      },
      NewExpression(node: Node) {
        if (identifier((node as unknown as Loose).callee as Loose) === 'XMLHttpRequest') {
          context.report({ node: node as unknown as { range: [number, number] }, messageId: 'untracedRequest' });
        }
      },
      ImportDeclaration(node: Node) {
        const source = (node as unknown as { source: { value: unknown } }).source.value;
        if (source === 'axios') {
          context.report({ node: node as unknown as { range: [number, number] }, messageId: 'untracedRequest' });
        }
      },
    };
  },
};

export default rule;
