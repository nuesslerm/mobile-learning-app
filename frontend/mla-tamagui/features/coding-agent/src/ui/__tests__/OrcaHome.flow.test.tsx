import {
  act,
  routerHarness,
  screen,
  userEvent,
} from '@lib/flow-test-harness';
import { BackHandler, Platform } from 'react-native';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { app } from '../../__tests__/flowApp';

describe('The default Orca home', () => {
  beforeEach(() => {
    routerHarness().reset();
  });

  it('Given the default presentation, when the home renders, then the five Orca tabs show in order with the feed active', async () => {
    await app.render('/coding-agent');
    await screen.findByRole('tab', { name: 'Feed' });

    const tabs = screen.getAllByRole('tab');
    expect(tabs.map((tab) => tab.getAttribute('aria-label'))).toEqual([
      'Feed',
      'Bots',
      'Agents',
      'Usage',
      'Automations',
    ]);
    expect(tabs.map((tab) => tab.getAttribute('aria-selected') === 'true')).toEqual([true, false, false, false, false]);
    expect(screen.getByRole('heading', { name: 'Connect your desktop' })).toBeTruthy();
  });

  it('Given the default home, when the user opens the agents tab, then it shows the agents empty state, its search and its options', async () => {
    await app.render('/coding-agent');
    await screen.findByRole('tab', { name: 'Feed' });

    await userEvent.click(screen.getByRole('tab', { name: 'Agents' }));

    expect(screen.getByRole('heading', { name: 'No agents running' })).toBeTruthy();
    expect(
      screen.getByText('Pair a desktop to see its agents here.')
    ).toBeTruthy();

    await userEvent.click(screen.getByRole('button', { name: 'Search agents' }));
    await userEvent.type(screen.getByTestId('HomeSearchField'), 'codex');
    expect(
      screen.getByRole('heading', { name: 'No agents match “codex”' })
    ).toBeTruthy();

    await userEvent.click(screen.getByRole('button', { name: 'Agent list options' }));
    expect(await screen.findByText('Unread only')).toBeTruthy();
    expect(screen.getByText('Show worker agents')).toBeTruthy();
    expect(screen.getByText('Mark all read')).toBeTruthy();
  });

  it('Given the default home, when the user opens the usage tab, then it shows the usage empty state', async () => {
    await app.render('/coding-agent');
    await screen.findByRole('tab', { name: 'Feed' });

    await userEvent.click(screen.getByRole('tab', { name: 'Usage' }));

    expect(screen.getByRole('heading', { name: 'No usage yet' })).toBeTruthy();
    expect(
      screen.getByText('Pair a desktop to see agent account usage.')
    ).toBeTruthy();
  });

  it('Given the default home, when the user opens the automations tab, then it shows the automations empty state', async () => {
    await app.render('/coding-agent');
    await screen.findByRole('tab', { name: 'Feed' });

    await userEvent.click(screen.getByRole('tab', { name: 'Automations' }));

    expect(screen.getByRole('heading', { name: 'Schedule agent work' })).toBeTruthy();
    expect(
      screen.getByText('Pair a desktop to view and run automations.')
    ).toBeTruthy();
  });

  it('Given an unpaired Feed, when the user opens Bots and returns to the gear, then Bots explains pairing and Settings opens from Feed', async () => {
    await app.render('/coding-agent');
    await userEvent.click(await screen.findByRole('tab', { name: 'Bots' }));
    expect(await screen.findByText('Pair a desktop to see its bots here.')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Settings' })).toBeNull();
    await userEvent.click(screen.getByRole('tab', { name: 'Feed' }));
    await userEvent.click(screen.getByRole('button', { name: 'Settings' }));
    expect(routerHarness().calls()).toContainEqual(['push', '/coding-agent/settings']);
  });

  it('Given Android with another home tab open, when Hardware Back runs, then it returns to Feed and clears its listener', async () => {
    // Given
    const platform = Platform.OS;
    const handlers = new Set<Parameters<typeof BackHandler.addEventListener>[1]>();
    // oxlint-disable-next-line no-restricted-properties -- react-native's BackHandler has no native runtime in jsdom
    const listen = vi.spyOn(BackHandler, 'addEventListener').mockImplementation((_event, handler) => {
      handlers.add(handler);
      return { remove: () => { handlers.delete(handler); } };
    });
    Object.assign(Platform, { OS: 'android' });
    try {
      const session = await app.render('/coding-agent');
      const feed = await screen.findByRole('tab', { name: 'Feed' });
      expect(handlers.size).toBe(0);
      await userEvent.click(screen.getByRole('tab', { name: 'Bots' }));

      // When
      const back = [...handlers][0];
      act(() => expect(back?.({} as never)).toBe(true));

      // Then
      expect(feed.getAttribute('aria-selected')).toBe('true');
      expect(handlers.size).toBe(0);
      await userEvent.click(screen.getByRole('tab', { name: 'Bots' }));
      expect(handlers.size).toBe(1);
      session.unmount();
      expect(handlers.size).toBe(0);
    } finally {
      Object.assign(Platform, { OS: platform });
      listen.mockRestore();
    }
  });

  it('Given the default home, when pairing is opened and dismissed, then the unpaired feed returns', async () => {
    await app.render('/coding-agent');
    await userEvent.click(await screen.findByRole('button', { name: 'Pair desktop' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Back' }));
    expect(await screen.findByRole('heading', { name: 'Connect your desktop' })).toBeTruthy();
  });
});
