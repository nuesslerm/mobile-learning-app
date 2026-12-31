import type { Node } from 'estree';

import type { Rule } from '@/core/rules/index.js';

type Loose = { type: string; [key: string]: unknown };

const HANDLER = /Handlers?$/;
const HOOK_OR_PROVIDER = /^use[A-Z]|^[A-Z]\w*Provider$/;
const PORTS_HOOK = /^use\w*Ports$/;

/** The names of the values an `export` statement hands out; types are free. */
function exported(node: Loose): { name: string; at: Loose }[] {
  if (node.exportKind === 'type') return [];
  const declaration = node.declaration as Loose | null;
  if (declaration?.type === 'VariableDeclaration') {
    return (declaration.declarations as { id: Loose }[]).map(({ id }) => ({ name: id.type === 'Identifier' ? String(id.name) : '', at: id }));
  }
  if (declaration?.type === 'FunctionDeclaration' || declaration?.type === 'ClassDeclaration' || declaration?.type === 'TSEnumDeclaration') {
    const id = declaration.id as Loose;
    return [{ name: String(id.name), at: id }];
  }
  if (declaration) return [];
  return (node.specifiers as Loose[]).filter((one) => one.exportKind !== 'type').map((one) => ({ name: String((one.exported as Loose).name), at: one }));
}

const rule: Rule = {
  meta: {
    type: 'problem',
    docs: {
      description: 'The ring of the use cases exports use cases (handlers), the hooks and providers that lead to them, and types. Anything else is private or belongs to domain/.',
    },
    schema: [],
    messages: {
      other: '`{{name}}` is not a use case. A file of this ring exports handlers (`<message>Handler`), hooks (`use…`), providers and types. Make it private, or move it: a pure rule to domain/, an adapter to data/, wiring to di/.',
      ports: '`{{name}}` hands ports to a hook, so what the hook asks of them has no use case and no span. Hand out what `bindUseCases` returns instead.',
      all: 'Name what is exported: `export *` hides what this ring hands out.',
    },
  },
  create(context) {
    const report = (node: Loose, messageId: string, data?: Record<string, string>) => context.report({ node: node as unknown as { range: [number, number] }, messageId, data });
    return {
      ExportNamedDeclaration(node: Node) {
        for (const { name, at } of exported(node as unknown as Loose)) {
          if (PORTS_HOOK.test(name)) report(at, 'ports', { name });
          else if (!HANDLER.test(name) && !HOOK_OR_PROVIDER.test(name)) report(at, 'other', { name });
        }
      },
      ExportDefaultDeclaration(node: Node) {
        report(node as unknown as Loose, 'other', { name: 'default' });
      },
      ExportAllDeclaration(node: Node) {
        if ((node as unknown as Loose).exportKind !== 'type') report(node as unknown as Loose, 'all');
      },
    };
  },
};

export default rule;
