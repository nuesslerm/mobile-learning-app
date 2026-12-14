import { describe, expect, it } from 'vitest';

import { appearanceHintCopy, DESIGN_NAMES, skinChoicesFor } from '../appearanceSkin';

describe('appearanceSkin', () => {
  it('maps skin ids to display names and choices', () => {
    expect(DESIGN_NAMES).toEqual({ tamagui: 'App', orca: 'Orca', rn: 'React Native', shadcn: 'shadcn' });
    expect(skinChoicesFor(['tamagui', 'orca'])).toEqual([
      { value: 'tamagui', label: 'App' },
      { value: 'orca', label: 'Orca' },
    ]);
    expect(skinChoicesFor(['orca'])).toEqual([{ value: 'orca', label: 'Orca' }]);
  });

  it('Given a multi-skin build, when reading the design hint, then it describes switching on the current page', () => {
    expect(appearanceHintCopy(true)).toContain('current page');
    expect(appearanceHintCopy(false)).toContain('another build of the app');
  });
});
