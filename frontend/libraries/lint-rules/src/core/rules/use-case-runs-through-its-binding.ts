import type { Node } from 'estree';

import type { Rule } from '@/core/rules/index.js';

type Loose = { type: string; [key: string]: unknown };

const HANDLER = /\w+Handler$/;
/** The map a package lists its handlers in. */
const HANDLERS = /^(handlers|\w+Handlers)$/;
/** A path inside the package: another package's `…Handler` is no use case of this one. */
const OWN_FILE = /^(\.|@\/)/;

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
    // Only names the file imports or declares at its top are handlers of use cases; a component's `pressHandler` or a test's list of `handlers` is not.
    const handlers = new Set<string>();
    const note = (name: string) => {
      if (HANDLER.test(name) || HANDLERS.test(name)) handlers.add(name);
    };
    return {
      ImportDeclaration(node: Node) {
        const { source, specifiers } = node as unknown as { source: { value: string }; specifiers: { local: Loose }[] };
        if (!OWN_FILE.test(source.value)) return;
        for (const { local } of specifiers) note(nameOf(local));
      },
      ExportNamedDeclaration(node: Node) {
        const declaration = (node as unknown as Loose).declaration as Loose | null;
        for (const { id } of (declaration?.declarations as { id: Loose }[] | undefined) ?? []) note(nameOf(id));
      },
      CallExpression(node: Node) {
        const callee = (node as unknown as Loose).callee as Loose;
        const [called, shape] = callee.type === 'MemberExpression' ? [nameOf(callee.object as Loose), HANDLERS] : [nameOf(callee), HANDLER];
        if (handlers.has(called) && shape.test(called)) context.report({ node: node as unknown as { range: [number, number] }, messageId: 'bare' });
      },
    };
  },
};

export default rule;
