import type { Node } from 'estree';

import type { Rule, RuleContext } from '@/core/rules/index.js';

interface Syntax {
  type: string;
  name?: string;
  value?: Syntax | string;
  expression?: Syntax;
  consequent?: Syntax;
  alternate?: Syntax;
  init?: Syntax;
  callee?: Syntax;
  arguments?: Syntax[];
  elements?: (Syntax | null)[];
  object?: Syntax;
  property?: Syntax;
  computed?: boolean;
  imported?: Syntax;
  source?: Syntax;
}

interface Definition {
  node: Syntax;
  parent: Syntax | null;
}

interface Scope {
  set: Map<string, { defs: Definition[] }>;
  upper: Scope | null;
}

type ScopedContext = RuleContext & { sourceCode: { getScope(node: Syntax): Scope } };

function definition(context: ScopedContext, id: Syntax): Definition | undefined {
  if (id.type !== 'Identifier' || !id.name) return undefined;
  for (let scope: Scope | null = context.sourceCode.getScope(id); scope; scope = scope.upper) {
    const binding = scope.set.get(id.name);
    if (binding) return binding.defs[0];
  }
  return undefined;
}

function isReactUseCallback(context: ScopedContext, callee: Syntax | undefined): boolean {
  if (!callee) return false;
  if (callee.type === 'Identifier') {
    const binding = definition(context, callee);
    return binding?.parent?.source?.value === 'react' && binding.node.imported?.name === 'useCallback';
  }
  if (callee.type !== 'MemberExpression' || !callee.object) return false;
  const member = callee.computed ? callee.property?.value : callee.property?.name;
  if (member !== 'useCallback') return false;
  const binding = definition(context, callee.object);
  return binding?.parent?.source?.value === 'react' &&
    (binding.node.type === 'ImportDefaultSpecifier' || binding.node.type === 'ImportNamespaceSpecifier');
}

function isDependentCallback(context: ScopedContext, target: Syntax | undefined, seen: Set<Syntax>): boolean {
  if (!target || seen.has(target)) return false;
  seen.add(target);
  if (target.type === 'Identifier') {
    return isDependentCallback(context, definition(context, target)?.node.init, seen);
  }
  if (target.type === 'ConditionalExpression') {
    return isDependentCallback(context, target.consequent, seen) || isDependentCallback(context, target.alternate, seen);
  }
  if (target.type !== 'CallExpression' || !isReactUseCallback(context, target.callee)) return false;
  const dependencies = target.arguments?.[1];
  return dependencies?.type === 'ArrayExpression' && (dependencies.elements?.length ?? 0) > 0;
}

const rule: Rule = {
  meta: {
    type: 'problem',
    docs: { description: 'Disallow React useCallback with dependencies in JSX refs.' },
    schema: [],
    messages: { dependentRefCallback: 'Keep ref callbacks stable. Handle state changes through an event, a store subscription, or a query.' },
  },
  create(context) {
    return {
      JSXAttribute(node: Node) {
        const attribute = node as unknown as { name: Syntax; value?: Syntax };
        if (attribute.name.type !== 'JSXIdentifier' || attribute.name.name !== 'ref') return;
        if (attribute.value?.type !== 'JSXExpressionContainer') return;
        if (isDependentCallback(context as ScopedContext, attribute.value.expression, new Set())) {
          context.report({ node: node as Node & { range: [number, number] }, messageId: 'dependentRefCallback' });
        }
      },
    };
  },
};

export default rule;
