import type { Node } from 'estree';

import type { Rule } from '@/core/rules/index.js';

const EFFECT_HOOKS = new Set(['useEffect', 'useLayoutEffect', 'useInsertionEffect']);

type Loose = { type: string; [key: string]: unknown };

function nameOf(node: Loose | undefined): string | undefined {
  if (node?.type === 'Identifier' && typeof node.name === 'string') return node.name;
  if (node?.type === 'Literal' && typeof node.value === 'string') return node.value;
  return undefined;
}

function requiresReact(node: Loose | undefined): boolean {
  if (node?.type !== 'CallExpression' || nameOf(node.callee as Loose) !== 'require') return false;
  const [argument] = node.arguments as Loose[];
  return argument?.type === 'Literal' && argument.value === 'react';
}

const rule: Rule = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'React effect hooks are banned outside the owner-approved effects library: derive during render, use an event handler, a key, TanStack Query in state/, or useSyncExternalStore.',
    },
    schema: [],
    messages: {
      noReactEffectHooks:
        '`{{name}}` is banned. Derive during render, handle it in the event handler, reset with a key, fetch with a TanStack Query hook in state/, subscribe with useSyncExternalStore. A hook that cannot be replaced goes into the effects library, and only with the owner approving it (issue 119).',
    },
  },
  create(context) {
    const namespaces = new Set(['React']);
    const members: { expression: Loose; objectName: string; name: string }[] = [];

    function report(expression: Loose, name: string) {
      context.report({
        node: expression as unknown as { range: [number, number] },
        messageId: 'noReactEffectHooks',
        data: { name },
      });
    }

    return {
      ImportDeclaration(node: Node) {
        const declaration = node as unknown as Loose;
        if ((declaration.source as Loose).value !== 'react') return;
        for (const specifier of declaration.specifiers as Loose[]) {
          const imported = nameOf(specifier.imported as Loose | undefined);
          if (specifier.type === 'ImportDefaultSpecifier' || specifier.type === 'ImportNamespaceSpecifier' || imported === 'default') {
            const local = nameOf(specifier.local as Loose);
            if (local) namespaces.add(local);
          }
          if (imported && EFFECT_HOOKS.has(imported)) report(specifier, imported);
        }
      },
      VariableDeclarator(node: Node) {
        const declaration = node as unknown as Loose;
        if (!requiresReact(declaration.init as Loose | undefined)) return;
        const id = declaration.id as Loose;
        if (id.type === 'Identifier') {
          const local = nameOf(id);
          if (local) namespaces.add(local);
        } else if (id.type === 'ObjectPattern') {
          for (const property of id.properties as Loose[]) {
            if (property.computed && (property.key as Loose | undefined)?.type !== 'Literal') continue;
            const key = nameOf(property.key as Loose | undefined);
            if (key && EFFECT_HOOKS.has(key)) report(property, key);
          }
        }
      },
      MemberExpression(node: Node) {
        const member = node as unknown as Loose;
        const object = member.object as Loose;
        const property = member.property as Loose;
        if (member.computed && property.type !== 'Literal') return;
        const name = nameOf(property);
        if (!name || !EFFECT_HOOKS.has(name)) return;
        if (requiresReact(object)) {
          report(member, name);
        } else {
          const objectName = object.type === 'Identifier' ? nameOf(object) : undefined;
          if (objectName) members.push({ expression: member, objectName, name });
        }
      },
      'Program:exit'() {
        for (const { expression, objectName, name } of members) {
          if (namespaces.has(objectName)) report(expression, `${objectName}.${name}`);
        }
      },
    };
  },
};

export default rule;
