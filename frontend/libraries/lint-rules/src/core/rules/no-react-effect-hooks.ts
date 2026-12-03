import type { Node } from 'estree';

import type { Rule } from '@/core/rules/index.js';

const EFFECT_HOOKS = new Set(['useEffect', 'useLayoutEffect', 'useInsertionEffect']);

type Loose = { type: string; [key: string]: unknown };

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
    return {
      ImportDeclaration(node: Node) {
        const decl = node as unknown as Loose;
        if ((decl.source as Loose).value !== 'react') return;
        for (const spec of decl.specifiers as Loose[]) {
          if (spec.type !== 'ImportSpecifier') continue;
          const imported = spec.imported as Loose;
          const name = imported.type === 'Identifier' ? (imported.name as string) : String(imported.value);
          if (EFFECT_HOOKS.has(name)) {
            context.report({ node: spec as unknown as { range: [number, number] }, messageId: 'noReactEffectHooks', data: { name } });
          }
        }
      },
      MemberExpression(node: Node) {
        const member = node as unknown as Loose;
        const object = member.object as Loose;
        const property = member.property as Loose;
        if (member.computed || object.type !== 'Identifier' || object.name !== 'React') return;
        if (property.type === 'Identifier' && EFFECT_HOOKS.has(property.name as string)) {
          context.report({ node: member as unknown as { range: [number, number] }, messageId: 'noReactEffectHooks', data: { name: `React.${property.name as string}` } });
        }
      },
    };
  },
};

export default rule;
