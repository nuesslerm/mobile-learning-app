import { describe, expect, it } from 'vitest';

import { agentThemeFrom } from '../agentTheme';

const COMPACT = {} as Parameters<typeof agentThemeFrom>[3];

describe('agent theme', () => {
  it('given a theme that answers no colors, when built, then the dark and light fallbacks differ and the names carry through', () => {
    const dark = agentThemeFrom(() => undefined, 'dark', 'Night', COMPACT);
    const light = agentThemeFrom(() => undefined, 'light', 'Day', COMPACT);

    expect([dark.scheme, dark.appearanceName, light.appearanceName]).toEqual(['dark', 'Night', 'Day']);
    expect(dark.colors.bgBase).toBe('#000000');
    expect(light.colors.bgBase).toBe('#ffffff');
  });

  it('given a theme that answers a color, when built, then it wins over the fallback and feeds the colors derived from it', () => {
    const theme = agentThemeFrom((name) => (name === 'background' ? '#123456' : name === 'color12' ? '#abcdef' : undefined), 'light', 'x', COMPACT);

    expect(theme.colors.bgBase).toBe('#123456');
    expect(theme.colors.surfaceBright).toBe('#abcdef');
    expect(theme.colors.chatForegroundStrong).toBe('#abcdef');
  });
});
