import { describe, expect, it } from 'vitest';

import type { MenuNode } from '../../ports/Menu';
import { isActionNode, validateMenuTree } from '../menuTree';

const action = (testID: string): MenuNode => ({ testID, label: testID, onSelect: () => undefined }) as unknown as MenuNode;
const section = (testID: string, items: MenuNode[]): MenuNode => ({ kind: 'section', testID, label: testID, items }) as unknown as MenuNode;

describe('menu tree', () => {
  it('given a node without a kind or of kind action, when asked, then it is an action; a section is not', () => {
    expect(isActionNode(action('a'))).toBe(true);
    expect(isActionNode({ ...action('b'), kind: 'action' } as MenuNode)).toBe(true);
    expect(isActionNode(section('s', []))).toBe(false);
  });

  it('given a tree where every testID is its own, when validated, then it is valid', () => {
    expect(validateMenuTree([action('a'), section('s', [action('b')])])).toEqual({ valid: true, duplicateIds: [] });
  });

  it('given a testID used twice across nesting, when validated, then it is reported once', () => {
    const tree = [action('a'), section('s', [action('a'), action('a')])];

    expect(validateMenuTree(tree)).toEqual({ valid: false, duplicateIds: ['a'] });
  });
});
