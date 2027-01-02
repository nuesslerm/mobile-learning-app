import { act, createFlowApp, fireEvent, screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { useState } from 'react';
import { afterEach, describe, expect, it } from 'vitest';

import type { BrowserConnection, WorkspaceLayout, WorkspaceTab, WorkspaceTabsPort } from '../../domain/workspaceTabs/tabs';
import { CodingAgentContainer, CODING_AGENT_OVERRIDES } from '../../di/CodingAgentContainer';
import { createFixturePorts } from '../../testing/fixturePorts';
import { usePageContextStore } from '../../state/pageContextStore';
import { SkinHarness } from '../../testing/SkinHarness';
import { BrowserTab } from './BrowserTab';

const layout: WorkspaceLayout = { checkout: 'c', directory: '/d', threadId: 't', active: 'b', tabs: [] };
const tab: WorkspaceTab = { id: 'b', resource: 'r', title: 'Browser', kind: 'browser' };

const asked: { x: number; y: number }[] = [];
const clicks: { x: number; y: number }[] = [];
const navigationRequests: (number | 'reload')[] = [];
let answer: ((element: unknown) => void) | undefined;
let reportNavigation: ((url: string, back: boolean, forward: boolean) => void) | undefined;
let reportError: ((message: string) => void) | undefined;
let latestConnection: { closed: boolean } | undefined;

const api = {
  async browser(_pair, _layout, _tab, _frame, failed, navigation, _focus, _pick, element) {
    const connectionReceipt = { closed: false };
    latestConnection = connectionReceipt;
    answer = element;
    reportNavigation = navigation;
    reportError = failed;
    const connection: Partial<BrowserConnection> = {
      inspect: (x, y) => void asked.push({ x, y }),
      click: (x, y) => void clicks.push({ x, y }),
      history: (delta) => void navigationRequests.push(delta),
      reload: () => void navigationRequests.push('reload'),
      resize: () => {},
      close: () => { connectionReceipt.closed = true; },
    };
    return connection as BrowserConnection;
  },
} as Partial<WorkspaceTabsPort> as WorkspaceTabsPort;

function Host() {
  const [fullscreen, setFullscreen] = useState(false);
  return (
    <CodingAgentContainer>
      <BrowserTab pair={{ endpoint: 'http://x', token: 't' }} layout={layout} tab={tab} color="#000"
        fullscreen={fullscreen} toggleFullscreen={() => setFullscreen(value => !value)} />
    </CodingAgentContainer>
  );
}

const app = createFlowApp({
  routes: { '../../routes/index.tsx': { default: Host } },
  routesRoot: '../../routes/',
  basePath: '/coding-agent',
  wrapper: SkinHarness,
});

const render = () => app.render('/coding-agent', { overrides: { [CODING_AGENT_OVERRIDES.name]: { ...createFixturePorts(), workspaceTabs: api } } });

afterEach(() => {
  asked.length = 0;
  clicks.length = 0;
  navigationRequests.length = 0;
  answer = undefined;
  reportNavigation = undefined;
  reportError = undefined;
  latestConnection = undefined;
  act(() => usePageContextStore.getState().clear());
});

const tapViewport = () => {
  const viewport = screen.getByLabelText('Desktop browser viewport');
  fireEvent.mouseDown(viewport, { clientX: 40, clientY: 30 });
  fireEvent.mouseUp(viewport, { clientX: 40, clientY: 30 });
};

describe('The Browser tab picks an element for the message', () => {
  it('Given reported browser history, when the navigation tools are pressed, then they request the correct directions and reload', async () => {
    await render();
    fireEvent.click(screen.getByLabelText('Back in browser'));
    expect(navigationRequests).toEqual([]);
    act(() => reportNavigation?.('https://example.test/', true, true));
    await userEvent.click(screen.getByLabelText('Back in browser'));
    await userEvent.click(screen.getByLabelText('Forward in browser'));
    await userEvent.click(screen.getByLabelText('Reload'));
    expect(navigationRequests).toEqual([-1, 1, 'reload']);
  });

  it('Given the Browser tab is open, when fullscreen is entered and exited, then the navigation tools hide and return', async () => {
    await render();
    tapViewport();
    await userEvent.click(await screen.findByLabelText('Enter fullscreen'));
    expect(await screen.findByLabelText('Exit fullscreen')).toBeTruthy();
    expect(screen.queryByLabelText('Reload')).toBeNull();
    await userEvent.click(screen.getByLabelText('Exit fullscreen'));
    expect(await screen.findByLabelText('Reload')).toBeTruthy();
  });

  it('Given a browser connection error, when reconnect is pressed, then a new connection replaces the old one', async () => {
    await render();
    const original = latestConnection;
    expect(original?.closed).toBe(false);
    act(() => reportError?.('Browser disconnected'));
    await userEvent.click(await screen.findByRole('button', { name: 'Reconnect browser' }));
    await waitFor(() => expect(latestConnection).not.toBe(original));
    expect(original?.closed).toBe(true);
    expect(latestConnection?.closed).toBe(false);
    expect(screen.queryByText('Browser disconnected')).toBeNull();
  });

  it('Given Pick is on, when the page is tapped, then the point is inspected instead of clicked and the answer becomes a chip', async () => {
    await render();
    await userEvent.click(screen.getByLabelText('Pick an element to add to the message'));
    tapViewport();
    await waitFor(() => expect(asked).toHaveLength(1));
    expect(clicks).toHaveLength(0);
    act(() => answer?.({ route: '/library', tag: 'button', label: 'Buy', text: 'Buy now' }));
    expect((await screen.findByTestId('PageContextChip')).textContent).toContain('button “Buy” on /library');
  });

  it('Given a chip, when it is tapped, then the context is dropped', async () => {
    await render();
    act(() => usePageContextStore.getState().selectElement({ route: '/', tag: 'div' }));
    await userEvent.click(await screen.findByTestId('PageContextChip'));
    await waitFor(() => expect(screen.queryByTestId('PageContextChip')).toBeNull());
  });

  it('Given Pick is off, when the page is tapped, then it is a click', async () => {
    await render();
    tapViewport();
    await waitFor(() => expect(clicks).toHaveLength(1));
    expect(asked).toHaveLength(0);
  });
});
