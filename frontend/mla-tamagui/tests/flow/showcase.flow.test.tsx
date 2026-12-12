import type { ComponentType } from 'react';
import {
  act,
  createFlowApp,
  screen,
  userEvent,
  waitFor, flowSkin } from '@lib/flow-test-harness';
import { DESIGN_LABELS, resetSkinSelection } from '@lib/skin';
import { preloadMascotRenderer } from '@lib/skin/mascot';
import { useKeyboardStore } from '@lib/tamagui-design-system';
import { Platform } from 'react-native';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

const app = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../app/**/*.tsx'),
  routesRoot: '../../app/',
  includeRootLayout: true,
});

const pick = async (id: string) => {
  await userEvent.click(await screen.findByTestId('ShowcaseItemButton'));
  await userEvent.click(await screen.findByTestId(`ShowcaseItem-${id}`));
};

describe(`Design system showcase (${flowSkin})`, () => {
  // The mascot renderer loads on its own clock; load it up front so a test waits for drawing, not for a module.
  beforeAll(() => preloadMascotRenderer());
  afterEach(() => {
    resetSkinSelection(flowSkin === 'orca' ? 'orca' : 'tamagui');
  });

  it('given the showcase route, when it renders, then the first item shows the active skin and Expo UI versions', async () => {
    await app.render('/showcase');

    expect((await screen.findByTestId('ShowcaseItemTitle')).textContent).toBe('Text');
    expect(screen.getByTestId('ShowcaseText-SkinLabel').textContent).toBe(
      DESIGN_LABELS[flowSkin === 'orca' ? 'orca' : 'tamagui']
    );
    expect(screen.getByTestId('ShowcaseText-ExpoUi')).toBeTruthy();
  });

  it('given a dev/lab build, when the inline skin switcher toggles between App and Orca, then Showcase previews switch cleanly', async () => {
    const session = await app.render('/showcase');

    expect(await screen.findByTestId('ShowcaseSkinSwitch')).toBeTruthy();
    const other = flowSkin === 'orca' ? 'tamagui' : 'orca';
    await session.tap(`ShowcaseSkinSwitch-${other}`);

    await waitFor(() => {
      expect(screen.getByTestId('ShowcaseText-SkinLabel').textContent).toBe(DESIGN_LABELS[other]);
    });
  });

  it('given the showcase, when the item button is tapped, then a bottom sheet lists every item under its item type', async () => {
    await app.render('/showcase');
    expect(screen.getByRole('button', { name: 'Browse components' })).toBeTruthy();
    await userEvent.click(await screen.findByTestId('ShowcaseItemButton'));

    await screen.findByTestId('ShowcaseItemSheetHeader');
    expect(screen.getByRole('heading', { name: 'Choose a component' })).toBeTruthy();
    for (const group of ['basics', 'inputs', 'surfaces', 'overlays', 'navigation', 'coding-agent']) {
      expect(screen.getByTestId(`ShowcaseItemGroup-${group}`)).toBeTruthy();
    }
    expect(screen.getByTestId('ShowcaseItem-button')).toBeTruthy();
    expect(screen.getByTestId('ShowcaseItem-sheet')).toBeTruthy();
    expect(screen.getByTestId('ShowcaseItem-diff-view')).toBeTruthy();
  });

  it('given the open picker, when Button is chosen, then the sheet closes and the Button item shows the Expo UI buttons beside the DS ones', async () => {
    await app.render('/showcase');
    await pick('button');

    await waitFor(() => {
      expect(screen.getByTestId('ShowcaseItemTitle').textContent).toBe('Button');
    });
    expect(screen.getByTestId('ButtonDefault')).toBeTruthy();
    expect(screen.getByTestId('ExpoButtonFilled')).toBeTruthy();
    expect(screen.queryByTestId('ShowcaseItemSheetHeader')).toBeNull();
  });

  it('given an item Expo UI has no counterpart for, when Badge is chosen, then the Expo UI section says so', async () => {
    await app.render('/showcase');
    await pick('badge');

    expect(await screen.findByTestId('BadgePrimary')).toBeTruthy();
    expect(screen.getByTestId('ShowcaseBadge-NoExpoUi').textContent).toBe(
      'No Expo UI equivalent.'
    );
  });

  it('given a link with an item id, when the route renders, then that item is shown', async () => {
    await app.render('/showcase', { search: { item: 'diff-view' } });

    expect(await screen.findByTestId('Showcase-CodingAgent-DiffView')).toBeTruthy();
  });

  it('given a link to the mascots, when the route renders, then all five are drawn, each in every pose on one canvas', async () => {
    await app.render('/showcase', { search: { item: 'mascots' } });

    for (const id of ['pip', 'bolt', 'wisp', 'brew', 'sprout']) {
      const strip = await screen.findByTestId(`ShowcaseMascots-${id}-Strip`);
      // The strip holds its place until the renderer module loads, so wait for the drawing, not the placeholder.
      await waitFor(() => expect(strip.querySelectorAll('[data-skia="Group"] > [data-skia="Group"]').length).toBeGreaterThan(0));
    }
    expect(screen.getByText('Sprout')).toBeTruthy();
  });

  it('given a link to one mascot, when the route renders, then its ten poses are labelled in each of the two sets', async () => {
    await app.render('/showcase', { search: { item: 'mascot-bolt' } });

    for (const label of ['Docked', 'Waving', 'Dangling', 'Needs you', 'Working', 'Idle', 'Celebrating', 'Thinking', 'Sleepy', 'Oops']) {
      expect(await screen.findAllByText(label)).toHaveLength(2);
    }
  });

  it('given a link to one mascot, when the route renders, then it draws the ten poses once in each set, Vector and Rendered', async () => {
    await app.render('/showcase', { search: { item: 'mascot-bolt' } });

    for (const look of ['vector', 'rendered']) {
      for (const first of ['docked', 'needs-you', 'celebrating', 'oops']) {
        expect(await screen.findByTestId(`ShowcaseMascot-bolt-${look}-${first}`)).toBeTruthy();
      }
    }
    expect(screen.getByText('Rendered')).toBeTruthy();
  });

  it('given the navigation drawer example, when the drawer is opened and dismissed, then the example stays selected', async () => {
    const session = await app.render('/showcase', { search: { item: 'drawer' } });
    await session.tap('ShowcaseOpenDrawer');

    await userEvent.click(await screen.findByRole('button', { name: 'Close drawer' }));

    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Close drawer' })).toBeNull();
      expect(screen.getByTestId('ShowcaseItemTitle').textContent).toBe('Navigation drawer');
    });
  });

  it('given the bottom sheet item, when the compact example is opened, then its sheet shows with a labelled handle', async () => {
    await app.render('/showcase');
    await pick('sheet');
    await userEvent.click(await screen.findByTestId('ShowcaseSheetOpenCompact'));

    expect(await screen.findByTestId('ShowcaseSheetCompactHeader')).toBeTruthy();
    expect(screen.getByTestId('ShowcaseSheetCompactHandle')).toBeTruthy();
  });

  it('given the glass approval picker, when another mode is chosen, then the selection stays checked after reopening', async () => {
    const session = await app.render('/showcase', { search: { item: 'glass-picker' } });
    await session.tap('ShowcaseOpenApprovals');
    expect(await screen.findByRole('radio', { name: 'Approve for me', checked: true })).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Learn more' }).getAttribute('href')).toBe(
      'https://developers.openai.com/codex/agent-approvals-security'
    );

    await session.tap('ShowcaseApproval-full');
    expect(await screen.findByRole('radio', { name: 'Full access', checked: true })).toBeTruthy();

    await session.tap('ShowcaseApprovalSheetHandle');
    expect(screen.queryByRole('radio', { name: 'Full access' })).toBeNull();
    expect(screen.getByTestId('ShowcaseApprovalValue').textContent).toBe('Full access');

    await session.tap('ShowcaseOpenApprovals');
    expect(await screen.findByRole('radio', { name: 'Full access', checked: true })).toBeTruthy();
    await session.tap('ShowcaseApproval-automatic');
    expect(await screen.findByRole('radio', { name: 'Approve for me', checked: true })).toBeTruthy();
  });

  it.runIf(flowSkin === 'tamagui')('given the iOS form sheet, when its field opens the keyboard, then the sheet stays anchored', async () => {
    const platform = Platform as { OS: string };
    const originalOS = platform.OS;
    try {
      const session = await app.render('/showcase', { search: { item: 'sheet' } });
      await screen.findByTestId('ShowcaseSheetOpenForm');
      platform.OS = 'ios';
      await session.tap('ShowcaseSheetOpenForm');
      await session.tap('ShowcaseSheetFormField');

      const sheet = screen.getByTestId('ShowcaseSheetForm').closest('[data-sheet="true"]');
      expect(sheet?.getAttribute('data-keyboard-lift')).toBe('0');
      await act(async () => {
        useKeyboardStore.getState().setKeyboardShown(300);
      });

      expect(sheet?.getAttribute('data-keyboard-lift')).toBe('0');
    } finally {
      await act(async () => {
        useKeyboardStore.getState().setKeyboardHidden();
      });
      platform.OS = originalOS;
    }
  });

  it.runIf(flowSkin === 'tamagui')('given the bottom sheet item, when the scrolling example is opened, then its rows render in the sheet', async () => {
    await app.render('/showcase');
    await pick('sheet');
    await userEvent.click(await screen.findByTestId('ShowcaseSheetOpenScroll'));

    expect(await screen.findByTestId('ShowcaseSheetScrollRow-Row 1')).toBeTruthy();
    expect(screen.getByTestId('ShowcaseNavigationBack')).toBeTruthy();
    await userEvent.click(screen.getByTestId('ShowcaseSheetScrollHeaderClose'));
    await waitFor(() => expect(screen.queryByTestId('ShowcaseSheetScrollHeader')).toBeNull());
    expect(screen.getByTestId('ShowcaseNavigationBack')).toBeTruthy();
  });

  it('given the bottom sheet item, when the Expo scrolling example is opened and closed, then its list appears and is dismissed', async () => {
    await app.render('/showcase', { search: { item: 'sheet' } });
    await userEvent.click(await screen.findByTestId('ShowcaseExpoSheetOpenScroll'));

    expect(await screen.findByText('Row 24')).toBeTruthy();
    await userEvent.click(screen.getByTestId('ShowcaseExpoSheetHeaderClose'));

    await waitFor(() => expect(screen.queryByText('Row 24')).toBeNull());
  });

  it('given the alert dialog item, when Open AlertDialog is tapped, then the dialog shows', async () => {
    await app.render('/showcase');
    await pick('alert-dialog');
    await userEvent.click(await screen.findByTestId('ShowcaseDestructive'));

    await waitFor(() => {
      expect(screen.getByTestId('ShowcaseAlert')).toBeTruthy();
    });
  });
});
