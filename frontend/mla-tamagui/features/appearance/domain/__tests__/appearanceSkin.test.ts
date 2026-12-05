import { describe, expect, it } from 'vitest';

import { appearanceHintCopy, DESIGN_NAMES, skinChoicesFor } from '../appearanceSkin';

describe('appearanceSkin', () => {
  it('maps skin ids to display names and choices', () => {
    expect(DESIGN_NAMES).toEqual({ tamagui: 'App', orca: 'Orca' });
    expect(skinChoicesFor(['tamagui', 'orca'])).toEqual([
      { value: 'tamagui', label: 'App' },
      { value: 'orca', label: 'Orca' },
    ]);
    expect(skinChoicesFor(['orca'])).toEqual([{ value: 'orca', label: 'Orca' }]);
  });

  it('describes restart behavior only when multiple skins are available', () => {
    expect(appearanceHintCopy(true)).toContain('restarts the app');
    expect(appearanceHintCopy(false)).toContain('another build of the app');
  });
});
