import { drawerNavigationContext, flowRouterState, renderScreen } from '@lib/flow-test-harness';
import { fireEvent, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import { HomeTabHeader, ScreenHeader } from '@feature/shell/multiUi';
import * as production from '@feature/shell/singleTamaguiUi';

function drawerNav(actions: string[]) {
  return { getState: () => ({ type: 'drawer' }), dispatch: (action: { type: string }) => actions.push(action.type) };
}

function renderHeader(opts: { drawer: boolean; depth: number; onBack?: () => void }, actions: string[] = []) {
  flowRouterState().stackDepth = opts.depth;
  const Provider = drawerNavigationContext.Provider;
  renderScreen(
    <Provider value={opts.drawer ? drawerNav(actions) : undefined}>
      <ScreenHeader title="Screen" testID="Hdr" onBack={opts.onBack} />
    </Provider>
  );
}

afterEach(() => {
  flowRouterState().stackDepth = undefined;
  flowRouterState().outerStackDepth = undefined;
  flowRouterState().pathname = undefined;
});

describe('the top-left control of a screen header', () => {
  it('given a root screen under the drawer, when it renders, then the drawer button shows, no back arrow, and a tap opens the sidebar', () => {
    const actions: string[] = [];
    renderHeader({ drawer: true, depth: 0 }, actions);
    expect(screen.queryByTestId('HdrBack')).toBeNull();
    fireEvent.click(screen.getByLabelText('Open menu'));
    expect(actions).toEqual(['OPEN_DRAWER']);
  });

  it('given a root screen under the drawer that passes its own back handler, when it renders, then the drawer button still shows and the handler is not used', () => {
    const actions: string[] = [];
    let backs = 0;
    renderHeader({ drawer: true, depth: 0, onBack: () => (backs += 1) }, actions);
    expect(screen.queryByLabelText('Go back')).toBeNull();
    fireEvent.click(screen.getByLabelText('Open menu'));
    expect(actions).toEqual(['OPEN_DRAWER']);
    expect(backs).toBe(0);
  });

  it('given a screen with a screen below it, when it renders, then the back arrow shows and there is no drawer button', () => {
    let backs = 0;
    flowRouterState().pathname = '/dashboards/ci/run/48278737191';
    renderHeader({ drawer: true, depth: 1, onBack: () => (backs += 1) });
    expect(screen.queryByLabelText('Open menu')).toBeNull();
    fireEvent.click(screen.getByLabelText('Go back'));
    expect(backs).toBe(1);
  });

  it('given a pushed page that opened a fresh nested stack, when it renders, then the back arrow shows and there is no drawer button', () => {
    let backs = 0;
    flowRouterState().outerStackDepth = 1;
    flowRouterState().pathname = '/dashboards/ci/run/48278737191';
    renderHeader({ drawer: true, depth: 0, onBack: () => (backs += 1) });
    expect(screen.queryByLabelText('Open menu')).toBeNull();
    fireEvent.click(screen.getByLabelText('Go back'));
    expect(backs).toBe(1);
  });

  it('given a pushed page whose stacks all read index 0, as a stale nested state does, when its path is no drawer destination, then the back arrow shows', () => {
    let backs = 0;
    flowRouterState().pathname = '/dashboards/ci/run/48278737191';
    renderHeader({ drawer: true, depth: 0, onBack: () => (backs += 1) });
    expect(screen.queryByLabelText('Open menu')).toBeNull();
    fireEvent.click(screen.getByLabelText('Go back'));
    expect(backs).toBe(1);
  });

  it('given the dashboards page itself, when it renders under the drawer, then the drawer button shows', () => {
    flowRouterState().pathname = '/dashboards';
    renderHeader({ drawer: true, depth: 0 });
    expect(screen.getByLabelText('Open menu')).toBeTruthy();
  });

  it('given a screen with no drawer above it and nothing to go back to, when it renders, then the top left stays empty', () => {
    renderHeader({ drawer: false, depth: 0 });
    expect(screen.queryByLabelText('Open menu')).toBeNull();
    expect(screen.queryByLabelText('Go back')).toBeNull();
  });

  it('given a coding-agent home tab under the drawer, when it renders, then its header shows the drawer button and a tap opens the sidebar', () => {
    const actions: string[] = [];
    flowRouterState().stackDepth = 0;
    const Provider = drawerNavigationContext.Provider;
    renderScreen(
      <Provider value={drawerNav(actions)}>
        <HomeTabHeader title="Feed" />
      </Provider>
    );
    fireEvent.click(screen.getByLabelText('Open menu'));
    expect(actions).toEqual(['OPEN_DRAWER']);
  });

  it('given a home tab with no drawer above it, when it renders, then its header has no menu button', () => {
    flowRouterState().stackDepth = 0;
    renderScreen(<HomeTabHeader title="Feed" />);
    expect(screen.queryByLabelText('Open menu')).toBeNull();
  });

  it('given the production build, which has no skin switch, when a root screen under the drawer renders its header, then the drawer button shows there too', () => {
    const actions: string[] = [];
    flowRouterState().stackDepth = 0;
    const Provider = drawerNavigationContext.Provider;
    renderScreen(
      <Provider value={drawerNav(actions)}>
        <production.ScreenHeader title="Screen" testID="Hdr" onBack={() => undefined} />
      </Provider>
    );
    expect(screen.queryByLabelText('Go back')).toBeNull();
    fireEvent.click(screen.getByLabelText('Open menu'));
    expect(actions).toEqual(['OPEN_DRAWER']);
  });
});
