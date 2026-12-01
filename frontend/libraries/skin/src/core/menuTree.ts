import type { MenuActionNode, MenuNode } from '../ports/Menu';

export function isActionNode(node: MenuNode): node is MenuActionNode {
  return node.kind === undefined || node.kind === 'action';
}

/** Whether every node of a menu tree has a testID of its own, and which are used twice. */
export function validateMenuTree(items: readonly MenuNode[]): { valid: boolean; duplicateIds: string[] } {
  const seen = new Set<string>();
  const duplicateIds: string[] = [];
  const visit = (nodes: readonly MenuNode[]) => {
    for (const node of nodes) {
      if (seen.has(node.testID) && !duplicateIds.includes(node.testID)) duplicateIds.push(node.testID);
      seen.add(node.testID);
      if (node.kind === 'section' || node.kind === 'submenu') visit(node.items);
    }
  };
  visit(items);
  return { valid: duplicateIds.length === 0, duplicateIds };
}
