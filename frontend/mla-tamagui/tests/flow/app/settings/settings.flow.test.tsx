import {
  act,
  routerHarness,
  screen,
  userEvent,
  waitFor, flowSkin } from '@lib/flow-test-harness';
import { DESIGN_NAMES } from '../../../../features/appearance/domain/appearanceSkin';
import {
  useNativeHeaderStore,
  usePresetThemeStore,
} from '@lib/tamagui-design-system';
import { getMascotChoice, preloadMascotRenderer, resetMascotChoice } from '@lib/skin/mascot';
import { afterEach, beforeAll, beforeEach, describe, expect, it } from 'vitest';

import { app } from '../../app';

const ROWS: { label: string; href: string }[] = [
  { label: 'Ada Lovelace', href: '/settings/profile' },
  { label: 'Appearance', href: '/settings/appearance' },
  { label: 'Mascot', href: '/settings/mascot' },
  { label: 'Notifications', href: '/settings/notifications' },
  { label: 'Storage', href: '/settings/storage' },
  { label: 'About', href: '/settings/about' },
];

const opaqueBackground = (testID: string): boolean => {
  const el = screen.getByTestId(testID);
  const bg = window.getComputedStyle(el).backgroundColor;
  return Boolean(bg) && bg !== 'transparent' && bg !== 'rgba(0, 0, 0, 0)';
};

describe('Settings flow (index and appearance screens)', () => {
  // The mascot renderer loads on its own clock; load it up front so a test waits for drawing, not for a module.
  beforeAll(() => preloadMascotRenderer());
  beforeEach(() => {
    usePresetThemeStore.setState({ themeMode: 'system', activeThemeId: null });
  });
  afterEach(() => act(() => resetMascotChoice()));

  it('given a settings row with a value, when the index opens, then its label takes the free width, so the value sits on the right', async () => {
    await app.render('/settings');

    expect(window.getComputedStyle(screen.getByTestId('SettingsRow-AppearanceLabel')).flexGrow).toBe('1');
    expect(screen.getByTestId('SettingsRow-AppearanceValue').textContent).toBeTruthy();
  });

  it('given the index, when it opens, then the person is named at the top, over the preference rows', async () => {
    await app.render('/settings');

    expect(screen.getByTestId('SettingsRow-ProfileInitials').textContent).toBe('AL');
    expect(screen.getByTestId('SettingsRow-ProfileName').textContent).toBe('Ada Lovelace');
    expect(screen.getByTestId('SettingsRow-ProfileHint').textContent).toBe('View profile');
  });

  it('given the Notifications screen, when it opens, then a switch is as wide as its two choices, so the label beside it stays clear', async () => {
    await app.render('/settings/notifications');

    const parts = Array.from(screen.getByTestId('NotificationSettingsScreen-Toggle-push').querySelectorAll('*'));
    expect(parts.map((part) => part.textContent)).toEqual(expect.arrayContaining(['On', 'Off']));
    expect(parts.filter((part) => window.getComputedStyle(part).flexGrow === '1')).toEqual([]);
    expect(window.getComputedStyle(screen.getByTestId('NotificationSettingsScreen-RowLeading-push')).flexGrow).toBe('1');
  });

  it('given the Mascot screen with Pip chosen, when Bolt is tapped, then Bolt carries the check and the index row names it', async () => {
    await app.render('/settings/mascot');
    expect(screen.getByTestId('MascotSettingsScreen-Check-pip')).toBeTruthy();
    expect(screen.getAllByTestId(/^MascotSettingsScreen-Choice-[a-z]+$/)).toHaveLength(5);

    await userEvent.click(screen.getByTestId('MascotSettingsScreen-Choice-bolt'));

    await waitFor(() => expect(screen.getByTestId('MascotSettingsScreen-Check-bolt')).toBeTruthy());
    expect(screen.queryByTestId('MascotSettingsScreen-Check-pip')).toBeNull();
    expect(getMascotChoice()).toEqual({ style: 'vector', id: 'bolt' });

    await app.render('/settings');
    expect(screen.getByTestId('SettingsRow-MascotValue').textContent).toBe('Bolt · Vector');
  });

  it('given the Mascot screen, when Brew from the Rendered set is tapped, then the choice is the rendered Brew and its figure draws the Blender layers', async () => {
    await app.render('/settings/mascot');
    expect(screen.getAllByTestId(/^MascotSettingsScreen-Choice-[a-z]+-rendered$/)).toHaveLength(5);

    await userEvent.click(screen.getByTestId('MascotSettingsScreen-Choice-brew-rendered'));

    await waitFor(() => expect(screen.getByTestId('MascotSettingsScreen-Check-brew-rendered')).toBeTruthy());
    expect(getMascotChoice()).toEqual({ style: 'rendered', id: 'brew' });
    const layers = () => [...screen.getByTestId('MascotSettingsScreen-Choice-brew-rendered-Content').querySelectorAll('image')].map((node) => String(node.getAttribute('href')));
    await waitFor(() => expect(layers().some((href) => href.includes('brew/body'))).toBe(true));
    expect(layers().some((href) => href.includes('brew/mouth-grin'))).toBe(true);

    await app.render('/settings');
    expect(screen.getByTestId('SettingsRow-MascotValue').textContent).toBe('Brew · Rendered');
  });

  it('given the settings index renders, when it mounts, then the profile header and five rows are present and each carries the href the contract names', async () => {
    await app.render('/settings');
    const router = routerHarness();

    for (const { label, href } of ROWS) {
      const row = screen.getByText(label).closest('[data-testid]');
      expect(row).toBeTruthy();
      await userEvent.click(row as HTMLElement);
      expect(router.lastPush()).toBe(href);
    }
  });

  it('given a settings row rendered, when it is pressed, then navigation was requested for that row\u2019s href (asserted on the navigation call, not on the row\u2019s testID existing)', async () => {
    const router = routerHarness();
    await app.render('/settings');

    const appearanceRow = screen.getByText('Appearance').closest('[data-testid]');
    await userEvent.click(appearanceRow as HTMLElement);

    expect(router.lastPush()).toBe('/settings/appearance');
    expect(router.calls()).toHaveLength(1);
  });

  it.runIf(flowSkin === 'tamagui')('given the Appearance screen with preset tiles, when a preset tile is pressed, then the store holds that preset as the active theme', async () => {
    await app.render('/settings/appearance');

    await userEvent.click(
      screen.getByTestId('AppearanceSettingsScreen-ThemeTilePress-forest-fresh')
    );

    expect(usePresetThemeStore.getState().activeThemeId).toBe('forest-fresh');
  });

  it.runIf(flowSkin === 'tamagui')('given no theme was ever picked, when the Appearance screen renders, then the default theme tile is marked', async () => {
    usePresetThemeStore.setState({ activeThemeId: null });

    await app.render('/settings/appearance');

    expect(screen.getByTestId('AppearanceSettingsScreen-ThemeTilePress-ios-native').getAttribute('aria-selected')).toBe('true');
  });

  it.runIf(flowSkin === 'tamagui')('given themeMode is set to dark, when the Appearance screen renders, then the segmented control reports dark as selected', async () => {
    usePresetThemeStore.setState({ themeMode: 'dark' });

    await app.render('/settings/appearance');

    expect(
      opaqueBackground('AppearanceSettingsScreen-ModeControl-dark')
    ).toBe(true);
    expect(
      opaqueBackground('AppearanceSettingsScreen-ModeControl-light')
    ).toBe(false);
    expect(
      opaqueBackground('AppearanceSettingsScreen-ModeControl-system')
    ).toBe(false);
  });
});

describe.runIf(flowSkin === 'tamagui')('the Native headers row on the Appearance screen', () => {
  beforeEach(() => {
    useNativeHeaderStore.setState({ enabled: true });
  });

  it('given a fresh install, when the Appearance screen renders, then native headers are on', async () => {
    await app.render('/settings/appearance');

    expect(useNativeHeaderStore.getState().enabled).toBe(true);
    expect(
      screen.getByTestId('AppearanceSettingsScreen-NativeHeadersControl')
    ).not.toBeNull();
  });

  it('given the setting on, when the switch is flipped twice, then the setting goes off and back on', async () => {
    await app.render('/settings/appearance');

    await userEvent.click(
      screen.getByTestId('AppearanceSettingsScreen-NativeHeadersControl').querySelector('input')!
    );
    await waitFor(() =>
      expect(useNativeHeaderStore.getState().enabled).toBe(false)
    );
    await userEvent.click(
      screen.getByTestId('AppearanceSettingsScreen-NativeHeadersControl').querySelector('input')!
    );

    await waitFor(() =>
      expect(useNativeHeaderStore.getState().enabled).toBe(true)
    );
  });

  it('given the Appearance screen, when it renders, then the hint names the iOS system header and the off switch', async () => {
    await app.render('/settings/appearance');

    const hint = screen.getByTestId(
      'AppearanceSettingsScreen-NativeHeadersHint'
    );

    expect(hint.textContent).toContain('iOS system header');
    expect(hint.textContent).toContain("app's own header");
  });
});

describe('the design named on the Appearance screen', () => {
  it('given a build made for a skin, when the Appearance screen opens, then it names that design and offers no switch', async () => {
    await app.render('/settings/appearance');

    expect((await screen.findByTestId('AppearanceSettingsScreen-DesignName')).textContent).toBe(DESIGN_NAMES[flowSkin]);
    expect(screen.queryByTestId('AppearanceSettingsScreen-DesignControl')).toBeNull();
  });
});

describe(`Settings under the ${flowSkin} skin`, () => {
  it('Given a build made for the skin, When Settings opens, Then the person and the rows are there and a row asks for its screen', async () => {
    const router = routerHarness();

    await app.render('/settings');

    for (const { label } of ROWS) expect(screen.getByText(label)).toBeTruthy();
    await userEvent.click(screen.getByTestId('SettingsRow-About'));
    expect(router.lastPush()).toBe('/settings/about');
  });

  it.each([
    ['appearance', 'AppearanceSettingsScreen-DesignName'],
    ['profile', 'ProfileSettingsScreen-SignOutButton'],
    ['notifications', 'NotificationSettingsScreen-Toggle-push'],
    ['storage', 'StorageSettingsScreen-ClearCacheButton'],
    ['about', 'AboutSettingsScreen-Repository'],
  ])('Given a build made for the skin, When /settings/%s opens, Then the skin draws its controls', async (route, control) => {

    await app.render(`/settings/${route}`);

    expect(await screen.findByTestId(control)).toBeTruthy();
  });
});
