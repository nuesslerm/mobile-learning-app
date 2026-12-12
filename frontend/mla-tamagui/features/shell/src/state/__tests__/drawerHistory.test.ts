import { describe, expect, it } from 'vitest';

import { drawerCanGoBack } from '../drawerHistory';

const nav = (history: { type: string }[] | undefined, parentCanGoBack?: boolean) => ({
  getState: () => ({ history }),
  getParent: () => (parentCanGoBack === undefined ? undefined : { canGoBack: () => parentCanGoBack }),
});

describe('drawerCanGoBack', () => {
  it('Given a drawer entry left from a closed sidebar, when asked, then it is not back history', () => {
    expect(drawerCanGoBack(nav([{ type: 'route' }, { type: 'drawer' }], false))).toBe(false);
  });

  it('Given two visited screens, when asked, then back is possible', () => {
    expect(drawerCanGoBack(nav([{ type: 'route' }, { type: 'route' }]))).toBe(true);
  });

  it('Given a parent stack with a screen below, when asked, then back is possible', () => {
    expect(drawerCanGoBack(nav([{ type: 'route' }], true))).toBe(true);
  });

  it('Given no history at all, when asked, then back is not possible', () => {
    expect(drawerCanGoBack(nav(undefined))).toBe(false);
  });
});
