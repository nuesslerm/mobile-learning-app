import { act, createFlowApp, fireEvent, screen, userEvent, waitFor, within } from '@lib/flow-test-harness';
import { useNativeHeaderStore } from '@lib/tamagui-design-system';
import { resetMascotChoice, setMascotChoice } from '@lib/skin/mascot';
import AsyncStorage from '@react-native-async-storage/async-storage';
import { Platform, Text } from 'react-native';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { CODING_AGENT_OVERRIDES } from '../../di/CodingAgentContainer';
import { useAgentDock } from '../../state/agentDock';
import { useDockPlacement } from '../../state/dockPlacement';
import { useChatActivity } from '../../state/dockActivity';
import { useThreadShellStore } from '../../state/threadShellStore';
import { useDockPose } from '../../state/useDockPose';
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

// jsdom lays nothing out, so the window react-native-web reports is 0 x 0: give it a phone's size, as the device would.
const setWindow = (width?: number, height?: number) => {
  for (const [key, value] of [['clientWidth', width], ['clientHeight', height]] as const) {
    if (value === undefined) delete (document.documentElement as unknown as Record<string, unknown>)[key];
    else Object.defineProperty(document.documentElement, key, { configurable: true, value });
  }
  act(() => void window.dispatchEvent(new Event('resize')));
};
beforeEach(() => setWindow(393, 852));

afterEach(async () => {
  setWindow();
  await AsyncStorage.removeItem('coding-agent.dock.placement');
});

afterEach(() =>
  act(() => {
    useAgentDock.reset();
    useDockPlacement.reset();
    resetMascotChoice();
    useChatActivity.report('chat-1', null);
    useThreadShellStore.setState({ threads: [] });
    useDockPose.setTiming();
  })
);

const mascot = () => screen.getByTestId('AgentMascot');
const edge = () => (['left', 'right', 'bottom'] as const).find((side) => screen.queryByTestId(`AgentMascot-edge-${side}`)) ?? null;
const label = () => mascot().getAttribute('aria-label') ?? '';
const dragMascot = (to: { x: number; y: number }) => {
  fireEvent.pointerDown(mascot(), { clientX: 380, clientY: 300, pointerId: 1 });
  fireEvent.pointerMove(mascot(), { clientX: (380 + to.x) / 2, clientY: (300 + to.y) / 2, pointerId: 1 });
  fireEvent.pointerMove(mascot(), { clientX: to.x, clientY: to.y, pointerId: 1 });
  fireEvent.pointerUp(mascot(), { clientX: to.x, clientY: to.y, pointerId: 1 });
};

const pose = () => screen.queryByTestId(/^AgentMascot-pose-/)?.getAttribute('data-testid')?.replace('AgentMascot-pose-', '');
const running = { title: 'Fix login', latestTurn: { state: 'running' }, session: { status: 'running' } };
const setThreads = (threads: unknown[]) => act(() => useThreadShellStore.setState({ threads: threads as never }));

describe('The agent dock', () => {
  it('Given a screen with the mascot at the edge, when the mascot is tapped, then the agent layer opens over the app', async () => {
    await render();
    expect(screen.queryByTestId('AgentLayer')).toBeNull();
    await userEvent.click(screen.getByTestId('AgentMascot'));
    expect(await screen.findByTestId('AgentLayer')).toBeTruthy();
    expect(screen.getByText('The app underneath')).toBeTruthy();
  });

  it('Given the open layer, when the mascot is tapped again, then the dock reports closed', async () => {
    await render();
    await userEvent.click(screen.getByTestId('AgentMascot'));
    await screen.findByTestId('AgentLayer');
    await userEvent.click(screen.getByTestId('AgentMascot'));
    await waitFor(() => expect(useAgentDock.getState().open).toBe(false));
  });

  it('Given the open layer, when the scrim is tapped, then the dock closes but the layer stays mounted to keep its state', async () => {
    await render();
    await userEvent.click(screen.getByTestId('AgentMascot'));
    await screen.findByTestId('AgentLayer');
    const scrim = screen.getAllByLabelText(/Close the agent/).find((el) => el.getAttribute('data-testid') !== 'AgentMascot')!;
    await userEvent.click(scrim);
    await waitFor(() => expect(useAgentDock.getState().open).toBe(false));
    expect(screen.getByTestId('AgentLayer')).toBeTruthy();
  });

  it('Given the open layer, when the handle is pulled down far enough, then the dock closes', async () => {
    await render();
    await userEvent.click(screen.getByTestId('AgentMascot'));
    const handle = await screen.findByTestId('AgentLayerHandle');
    fireEvent.pointerDown(handle, { clientX: 100, clientY: 10, pointerId: 1 });
    fireEvent.pointerMove(handle, { clientX: 100, clientY: 160, pointerId: 1 });
    fireEvent.pointerUp(handle, { clientX: 100, clientY: 160, pointerId: 1 });
    await waitFor(() => expect(useAgentDock.getState().open).toBe(false));
  });

  it('Given iOS with native headers on and the open layer, when Chat UI settings open in it, then its own Back control shows and goes back', async () => {
    // Given iOS with the system header setting on, which the layer has no native stack to draw
    const realOS = Platform.OS;
    (Platform as { OS: string }).OS = 'ios';
    useNativeHeaderStore.setState({ enabled: true });
    try {
      await render();
      await userEvent.click(screen.getByTestId('AgentMascot'));
      const layer = within(await screen.findByTestId('AgentLayer'));
      // When Settings and then Chat UI open inside the layer
      await userEvent.click(await layer.findByRole('button', { name: 'Settings' }));
      await userEvent.click(await layer.findByRole('button', { name: 'Chat UI' }));
      // Then the screen draws its own Back control, and it returns to the settings list
      await userEvent.click(await layer.findByRole('button', { name: 'Back' }));
      expect(await layer.findByRole('button', { name: 'Chat UI' })).toBeTruthy();
    } finally {
      act(() => {
        (Platform as { OS: string }).OS = realOS;
        useNativeHeaderStore.setState({ enabled: false });
      });
    }
  });

  it('Given no running work, when the dock shows, then the mascot rests on the right edge, reads idle and no glow is drawn', async () => {
    await render();
    expect(label()).toBe('Open the agent. Agent idle');
    expect(edge()).toBe('right');
    expect(screen.getByTestId('AgentMascot-pip')).toBeTruthy();
    expect(screen.queryByTestId('AgentGlow')).toBeNull();
  });

  it('Given a running thread, when the dock shows, then the mascot reads its title and the glow is drawn', async () => {
    await render();
    setThreads([{ title: 'Fix login', latestTurn: { state: 'running' }, session: { status: 'running' } }]);
    await waitFor(() => expect(label()).toBe('Open the agent. Working on Fix login'));
    expect(screen.getByTestId('AgentGlow')).toBeTruthy();
  });

  it('Given a failed thread, when the dock shows, then the mascot reads Needs you and no glow is drawn', async () => {
    await render();
    setThreads([{ title: 'Broke', latestTurn: null, session: { status: 'error' } }]);
    await waitFor(() => expect(label()).toBe('Open the agent. Needs you: Broke'));
    expect(screen.queryByTestId('AgentGlow')).toBeNull();
  });

  it('Given a desktop chat that waits on an approval, when the dock shows, then the mascot reads Needs you with no glow', async () => {
    await render();
    act(() => useChatActivity.report('chat-1', { title: 'Deploy', needsYou: true }));
    await waitFor(() => expect(label()).toBe('Open the agent. Needs you: Deploy'));
    expect(screen.queryByTestId('AgentGlow')).toBeNull();
  });

  it('Given a desktop chat that is mid-turn, when the dock shows, then the mascot reads its title and the glow is drawn', async () => {
    await render();
    act(() => useChatActivity.report('chat-1', { title: 'New thread', needsYou: false }));
    await waitFor(() => expect(label()).toBe('Open the agent. Working on New thread'));
    expect(screen.getByTestId('AgentGlow')).toBeTruthy();
  });

  it('Given a running thread, when the dock shows, then the mascot is thinking', async () => {
    await render();
    setThreads([running]);
    await waitFor(() => expect(pose()).toBe('thinking'));
  });

  it('Given a running thread, when it fails, then the mascot says oops; a stopped one asks for you', async () => {
    await render();
    setThreads([running]);
    setThreads([{ title: 'Broke', latestTurn: { state: 'error' }, session: { status: 'error' } }]);
    await waitFor(() => expect(pose()).toBe('oops'));
    setThreads([{ title: 'Paused', latestTurn: null, session: { status: 'interrupted' } }]);
    await waitFor(() => expect(pose()).toBe('needs-you'));
  });

  it('Given a running thread, when it finishes, then the mascot celebrates and then rests', async () => {
    useDockPose.setTiming({ celebrateMs: 300, sleepAfterMs: 60_000 });
    await render();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'Date'] });
    try {
      setThreads([running]);
      setThreads([{ ...running, latestTurn: { state: 'completed' }, session: { status: 'ready' } }]);
      expect(pose()).toBe('celebrating');
      act(() => void vi.advanceTimersByTime(300));
      expect(pose()).toBe('leaning');
    } finally {
      vi.useRealTimers();
    }
  });

  it('Given an idle dock, when nothing runs for a long while, then the mascot falls asleep and a new run wakes it', async () => {
    useDockPose.setTiming({ celebrateMs: 300, sleepAfterMs: 300 });
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'Date'] });
    try {
      await render();
      expect(pose()).toBe('leaning');
      act(() => void vi.advanceTimersByTime(300));
      expect(pose()).toBe('sleepy');
      setThreads([running]);
      expect(pose()).toBe('thinking');
    } finally {
      vi.useRealTimers();
    }
  });

  it('Given the open layer, when the dock shows, then the mascot offers to close it', async () => {
    await render();
    await userEvent.click(mascot());
    await screen.findByTestId('AgentLayer');
    expect(label()).toBe('Close the agent. Agent idle');
  });

  it('Given the mascot on the right edge, when it is dragged to the left half and let go, then it docks on the left edge without opening the layer', async () => {
    await render();
    dragMascot({ x: 80, y: 420 });
    await waitFor(() => expect(edge()).toBe('left'));
    expect(useAgentDock.getState().open).toBe(false);
    expect(screen.queryByTestId('AgentLayer')).toBeNull();
  });

  it('Given the mascot on the right edge, when it is dragged near the bottom and let go, then it lands arms out and then leans on the bottom edge', async () => {
    await render();
    dragMascot({ x: 200, y: 830 });
    await waitFor(() => expect(edge()).toBe('bottom'));
    await waitFor(() => expect(pose()).toBe('peeking'));
    expect(screen.queryByTestId('AgentLayer')).toBeNull();
  });

  it('Given the mascot on the right edge, when it is dragged and let go, then it shows the landing pose on its way to the edge', async () => {
    await render();
    dragMascot({ x: 80, y: 420 });
    expect(pose()).toBe('landing');
    await waitFor(() => expect(pose()).toBe('leaning'));
  });

  it('Given the mascot moved to the left edge, when the app starts again, then it rests where it was left', async () => {
    const first = await render();
    dragMascot({ x: 80, y: 420 });
    await waitFor(() => expect(edge()).toBe('left'));
    const movedTo = mascot().style.transform;
    expect(useDockPlacement.get().side).toBe('left');
    first.unmount();
    act(() => useDockPlacement.reset());

    await render();
    await waitFor(() => expect(edge()).toBe('left'));
    expect(mascot().style.transform).toBe(movedTo);
  });

  it('Given the dock, when another mascot is picked in Settings, then the dock draws that one at once', async () => {
    await render();
    expect(screen.getByTestId('AgentMascot-pip')).toBeTruthy();
    act(() => setMascotChoice({ style: 'vector', id: 'bolt' }));
    expect(await screen.findByTestId('AgentMascot-bolt')).toBeTruthy();
    expect(screen.queryByTestId('AgentMascot-pip')).toBeNull();
  });

  it('Given the top of the screen, when it is pulled down, then the agent layer opens', async () => {
    await render();
    const zone = screen.getByTestId('AgentPullZone');
    fireEvent.pointerDown(zone, { clientX: 196, clientY: 2, pointerId: 1 });
    fireEvent.pointerMove(zone, { clientX: 196, clientY: 60, pointerId: 1 });
    fireEvent.pointerUp(zone, { clientX: 196, clientY: 60, pointerId: 1 });
    await waitFor(() => expect(useAgentDock.getState().open).toBe(true));
  });
});
