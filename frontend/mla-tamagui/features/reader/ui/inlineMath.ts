import temml from 'temml';

type MathNode = {
  type?: string;
  children?: MathNode[];
  text?: string;
  attributes?: { mathvariant?: string };
};

export type MathToken = { text: string; italic: boolean };

// Only flatten MathML that has a single baseline. A fraction, script or matrix needs full typesetting.
function collect(node: MathNode, tokens: MathToken[]): boolean {
  const { type, children } = node;
  if (!children?.length) return false;
  if (!type || type === 'math' || type === 'mrow') return children.every((child) => collect(child, tokens));
  if (!['mi', 'mo', 'mn', 'mtext'].includes(type)) return false;
  const text = children[0].text;
  if (!text || children.length !== 1) return false;
  const italic = type === 'mi' && !node.attributes?.mathvariant && /^[a-zA-Z]$/.test(text);
  const space = type === 'mo' && !/^[()[\]{}.,:!|]$/.test(text);
  tokens.push({ text: space ? ' ' + text + ' ' : text, italic });
  return true;
}

export function inlineMath(expression: string) {
  const tree: MathNode = temml.__renderToMathMLTree(expression, {
    trust: false,
    throwOnError: false,
    maxExpand: 128,
    maxSize: [6, 6],
  });
  const tokens: MathToken[] = [];
  return collect(tree, tokens) ? tokens : undefined;
}
