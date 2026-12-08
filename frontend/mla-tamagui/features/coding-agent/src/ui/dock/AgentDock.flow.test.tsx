import { act, createFlowApp, fireEvent, screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { Text } from 'react-native';
import { afterEach, describe, expect, it } from 'vitest';

import { CODING_AGENT_OVERRIDES } from '../../di/CodingAgentContainer';
import { agentDock } from '../../state/agentDock';
import { reportChatActivity } from '../../state/dockActivity';
import { useThreadShellStore } from '../../state/threadShellStore';
import { SkinHarness } from '../../testing/SkinHarness';
import { createFixturePorts } from '../../testing/fixturePorts';
import { CodingAgentContainer } from '../../di/CodingAgentContainer';
import { AgentDock } from './AgentDock';

function Host() {
  return (
    <AgentDock Container={CodingAgentContainer}>
      <Text>The app underneath</Text>
    </AgentDock>
  );
}

const app = createFlowApp({
  routes: { '../../routes/index.tsx': { default: Host } },
  routesRoot: '../../routes/',
  basePath: '/coding-agent',
  wrapper: SkinHarness,
});

const render = () => app.render('/coding-agent', { overrides: { [CODING_AGENT_OVERRIDES.name]: createFixturePorts() } });

afterEach(() =>
  act(() => {
    agentDock.reset();
    reportChatActivity('chat-1', null);
    useThreadShellStore.setState({ threads: [] });
  })
);

const setThreads = (threads: unknown[]) => act(() => useThreadShellStore.setState({ threads: threads as never }));

describe('The agent dock', () => {
  it('Given a screen with the pill, when the pill is tapped, then the agent layer opens over the app', async () => {
    await render();
    expect(screen.queryByTestId('AgentLayer')).toBeNull();
    await userEvent.click(screen.getByTestId('AgentPill'));
    expect(await screen.findByTestId('AgentLayer')).toBeTruthy();
    expect(screen.getByText('The app underneath')).toBeTruthy();
  });

  it('Given the open layer, when the pill is tapped again, then the dock reports closed', async () => {
    await render();
    await userEvent.click(screen.getByTestId('AgentPill'));
    await screen.findByTestId('AgentLayer');
    await userEvent.click(screen.getByTestId('AgentPill'));
    await waitFor(() => expect(agentDock.getState().open).toBe(false));
  });

  it('Given the open layer, when the scrim is tapped, then the dock closes but the layer stays mounted to keep its state', async () => {
    await render();
    await userEvent.click(screen.getByTestId('AgentPill'));
    await screen.findByTestId('AgentLayer');
    const scrim = screen.getAllByLabelText('Close the agent').find((el) => el.getAttribute('data-testid') !== 'AgentPill')!;
    await userEvent.click(scrim);
    await waitFor(() => expect(agentDock.getState().open).toBe(false));
    expect(screen.getByTestId('AgentLayer')).toBeTruthy();
  });

  it('Given the open layer, when the handle is pulled down far enough, then the dock closes', async () => {
    await render();
    await userEvent.click(screen.getByTestId('AgentPill'));
    const handle = await screen.findByTestId('AgentLayerHandle');
    fireEvent.pointerDown(handle, { clientX: 100, clientY: 10, pointerId: 1 });
    fireEvent.pointerMove(handle, { clientX: 100, clientY: 160, pointerId: 1 });
    fireEvent.pointerUp(handle, { clientX: 100, clientY: 160, pointerId: 1 });
    await waitFor(() => expect(agentDock.getState().open).toBe(false));
  });

  it('Given no running work, when the dock shows, then the pill says Agent and no glow is drawn', async () => {
    await render();
    expect(screen.getByTestId('AgentPill').textContent).toContain('Agent');
    expect(screen.queryByTestId('AgentGlow')).toBeNull();
  });

  it('Given a running thread, when the dock shows, then the pill carries its title and the glow is drawn', async () => {
    await render();
    setThreads([{ title: 'Fix login', latestTurn: { state: 'running' }, session: { status: 'running' } }]);
    await waitFor(() => expect(screen.getByTestId('AgentPill').textContent).toContain('Fix login'));
    expect(screen.getByTestId('AgentGlow')).toBeTruthy();
  });

  it('Given a failed thread, when the dock shows, then the pill says Needs you and no glow is drawn', async () => {
    await render();
    setThreads([{ title: 'Broke', latestTurn: null, session: { status: 'error' } }]);
    await waitFor(() => expect(screen.getByTestId('AgentPill').textContent).toContain('Needs you'));
    expect(screen.queryByTestId('AgentGlow')).toBeNull();
  });

  it('Given a desktop chat that waits on an approval, when the dock shows, then the pill says Needs you with no glow', async () => {
    await render();
    act(() => reportChatActivity('chat-1', { title: 'Deploy', needsYou: true }));
    await waitFor(() => expect(screen.getByTestId('AgentPill').textContent).toContain('Needs you'));
    expect(screen.queryByTestId('AgentGlow')).toBeNull();
  });

  it('Given a desktop chat that is mid-turn, when the dock shows, then the pill carries its title and the glow is drawn', async () => {
    await render();
    act(() => reportChatActivity('chat-1', { title: 'New thread', needsYou: false }));
    await waitFor(() => expect(screen.getByTestId('AgentPill').textContent).toContain('New thread'));
    expect(screen.getByTestId('AgentGlow')).toBeTruthy();
  });
});
