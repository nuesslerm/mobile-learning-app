import type { Node } from 'estree';

import type { Rule } from '@/core/rules/index.js';

type Loose = { type: string; [key: string]: unknown };

const HANDLER = /\w+Handler$/;
const HANDLERS = /^(handlers|\w+Handlers)$/;

const nameOf = (node: Loose | undefined): string => (node?.type === 'Identifier' ? String(node.name) : '');

const rule: Rule = {
  meta: {
    type: 'problem',
    docs: {
      description: 'A handler runs only through the function `bindUseCases` returns, which opens its span.',
    },
    schema: [],
    messages: {
      bare: 'A handler called by itself is a use case with no span. Run it through what `bindUseCases` returns: `run({ kind: "<Message>", … })`. Handlers that share steps share a private function.',
    },
  },
  create(context) {
    // Only names the file imports or declares at its top are handlers of use cases; a component's `pressHandler` is not.
    const handlers = new Set<string>();
    return {
      ImportSpecifier(node: Node) {
        const name = nameOf((node as unknown as Loose).local as Loose);
        if (HANDLER.test(name)) handlers.add(name);
      },
      ExportNamedDeclaration(node: Node) {
        const declaration = (node as unknown as Loose).declaration as Loose | null;
        for (const { id } of (declaration?.declarations as { id: Loose }[] | undefined) ?? []) {
          if (HANDLER.test(nameOf(id))) handlers.add(nameOf(id));
        }
      },
      CallExpression(node: Node) {
        const callee = (node as unknown as Loose).callee as Loose;
        const bare = handlers.has(nameOf(callee)) || (callee.type === 'MemberExpression' && HANDLERS.test(nameOf(callee.object as Loose)));
        if (bare) context.report({ node: node as unknown as { range: [number, number] }, messageId: 'bare' });
      },
    };
  },
};

export default rule;
