import type { ComponentType } from 'react';
import {
  act,
  createFlowApp,
  screen,
  userEvent,
  waitFor, within, flowSkin } from '@lib/flow-test-harness';
import { DESIGN_LABELS, resetSkinSelection } from '@lib/skin';
import { preloadMascotRenderer } from '@lib/skin/mascot';
import { useKeyboardStore } from '@lib/tamagui-design-system';
import { Platform } from 'react-native';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

const app = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../../../app/**/*.tsx'),
  routesRoot: '../../../../app/',
  includeRootLayout: true,
});

describe(`Design system showcase (${flowSkin})`, () => {
  // The mascot renderer loads on its own clock; load it up front so a test waits for drawing, not for a module.
  beforeAll(() => preloadMascotRenderer());
  afterEach(() => {
    resetSkinSelection(flowSkin);
  });

  it('given the showcase route, when it renders, then the first item shows the active skin only', async () => {
    await app.render('/showcase');

    expect((await screen.findByTestId('ShowcaseItemTitle-text')).textContent).toBe('Text');
    expect(screen.getByTestId('ShowcaseText-SkinLabel').textContent).toBe(
      DESIGN_LABELS[flowSkin]
    );
    expect(screen.queryByTestId('ShowcaseText-ExpoUi')).toBeNull();
  });

  it('given a dev/lab build, when the inline skin switcher toggles between App and Orca, then Showcase previews switch cleanly', async () => {
    const session = await app.render('/showcase');

    expect(await screen.findByTestId('ShowcaseSkinSwitch')).toBeTruthy();
    const other = flowSkin === 'orca' ? 'tamagui' : 'orca'; // any of the other three is a switch
    await session.tap(`ShowcaseSkinSwitch-${other}`);

    await waitFor(() => {
      expect(screen.getByTestId('ShowcaseText-SkinLabel').textContent).toBe(DESIGN_LABELS[other]);
    });
  });

  it('given the showcase, when it renders, then a chip jumps to each group, a scrubber runs the edge and only the first items are mounted', async () => {
    await app.render('/showcase');

    for (const group of ['basics', 'inputs', 'surfaces', 'overlays', 'navigation', 'charts', 'coding-agent', 'mascots']) {
      expect(await screen.findByTestId(`ShowcaseGroupChip-${group}`)).toBeTruthy();
    }
    expect(screen.getByTestId('ShowcaseGroup-basics')).toBeTruthy();
    expect(screen.getByTestId('ButtonDefault')).toBeTruthy();
    expect(screen.getByTestId('ShowcaseScrubber')).toBeTruthy();
    expect(screen.queryByTestId('ShowcaseItem-diff-view')).toBeNull();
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
    expect(within(screen.getByTestId('ShowcaseItem-mascots')).getByText('Sprout')).toBeTruthy();
  });

  it('given a link to one mascot, when the route renders, then its ten poses are labelled in each of the two sets', async () => {
    await app.render('/showcase', { search: { item: 'mascot-bolt' } });

    const item = within(await screen.findByTestId('ShowcaseItem-mascot-bolt'));
    for (const label of ['Docked', 'Waving', 'Dangling', 'Needs you', 'Working', 'Idle', 'Celebrating', 'Thinking', 'Sleepy', 'Oops']) {
      expect(await item.findAllByText(label)).toHaveLength(2);
    }
  });

  it('given a link to one mascot, when the route renders, then it draws the ten poses once in each set, Vector and Rendered', async () => {
    await app.render('/showcase', { search: { item: 'mascot-bolt' } });

    for (const look of ['vector', 'rendered']) {
      for (const first of ['docked', 'needs-you', 'celebrating', 'oops']) {
        expect(await screen.findByTestId(`ShowcaseMascot-bolt-${look}-${first}`)).toBeTruthy();
      }
    }
    expect(within(screen.getByTestId('ShowcaseItem-mascot-bolt')).getByText('Rendered')).toBeTruthy();
  });

  it('given the navigation drawer example, when the drawer is opened and dismissed, then the example stays selected', async () => {
    const session = await app.render('/showcase', { search: { item: 'drawer' } });
    await session.tap('ShowcaseOpenDrawer');

    await userEvent.click(await screen.findByRole('button', { name: 'Close drawer' }));

    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Close drawer' })).toBeNull();
      expect(screen.getByTestId('ShowcaseItemTitle-drawer').textContent).toBe('Navigation drawer');
    });
  });

  it('given the bottom sheet item, when the compact example is opened, then its sheet shows with a labelled handle', async () => {
    await app.render('/showcase', { search: { item: 'sheet' } });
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
    await app.render('/showcase', { search: { item: 'sheet' } });
    await userEvent.click(await screen.findByTestId('ShowcaseSheetOpenScroll'));

    expect(await screen.findByTestId('ShowcaseSheetScrollRow-Row 1')).toBeTruthy();
    expect(screen.getByTestId('ShowcaseNavigationMenu')).toBeTruthy();
    await userEvent.click(screen.getByTestId('ShowcaseSheetScrollHeaderClose'));
    await waitFor(() => expect(screen.queryByTestId('ShowcaseSheetScrollHeader')).toBeNull());
    expect(screen.getByTestId('ShowcaseNavigationMenu')).toBeTruthy();
  });

  it('given the alert dialog item, when Open AlertDialog is tapped, then the dialog shows', async () => {
    await app.render('/showcase', { search: { item: 'alert-dialog' } });
    await userEvent.click(await screen.findByTestId('ShowcaseDestructive'));

    await waitFor(() => {
      expect(screen.getByTestId('ShowcaseAlert')).toBeTruthy();
    });
  });

  it('given an item whose states draw on the screen, when a state is opened, closed and opened again, then its sheet shows each time', async () => {
    await app.render('/showcase', { search: { item: 'sheet-scroll' } });
    expect(await screen.findByTestId('ShowcaseOpen-sheet-scroll-rows')).toBeTruthy();
    expect(screen.queryByTestId('ShowcaseOverlayHeader')).toBeNull();

    for (const _turn of [1, 2]) {
      await userEvent.click(screen.getByTestId('ShowcaseOpen-sheet-scroll-rows'));
      expect(await screen.findByTestId('ShowcaseOverlayRow-Row 1')).toBeTruthy();
      await userEvent.click(screen.getByTestId('ShowcaseOverlayHeaderClose'));
      await waitFor(() => expect(screen.queryByTestId('ShowcaseOverlayHeader')).toBeNull());
    }
  });
});
