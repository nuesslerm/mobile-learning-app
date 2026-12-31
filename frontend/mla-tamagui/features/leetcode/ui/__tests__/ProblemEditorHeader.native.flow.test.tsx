import {
  act,
  createFakeAudioRecorder,
  createFakeVoiceEditTransport,
  flowSkin,
  routerHarness,
  screen,
  setLiquidGlass,
  setStackHeadersRendered,
  userEvent,
  waitFor,
  within,
  type FlowSession,
} from '@lib/flow-test-harness';

import { app } from '../../../../tests/flow/app';
import AsyncStorage from '@react-native-async-storage/async-storage';
import { useNativeHeaderStore } from '@lib/tamagui-design-system';
import { Platform } from 'react-native';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { useCodeHistoryStore } from '../../state/codeHistoryStore';
import { useRunnerSettingStore } from '../../state/runnerSettingStore';
import { DEFAULT_RUNNER } from '../../domain/editor-settings/defaults';
import { useUnsavedChangesRequestStore } from '../../state/unsavedChangesRequestStore';
import { useLeetCodeAuthStore, type CodeRunnerPort, type LeetCodeGatewayPort, type LeetCodePortOverrides, type RunResponse, type VoiceEditTransportPort } from '../..';

// The editor's glass layout through the native twin (iOS with Liquid Glass, the setting on): wiring, grouping and the busy piece. The glass
// itself, the morph and UIKit's menu behaviour are the phone's to show.

const ACCEPTED: RunResponse = {
  source: 'backend-run',
  kind: 'test',
  state: 'SUCCESS',
  requestId: 'flow-request',
  run_success: true,
  status_msg: 'Accepted',
  total_correct: 5,
  total_testcases: 5,
};

const gateway: LeetCodeGatewayPort = {
  userStatus: vi.fn(async () => ({ isSignedIn: true, username: 'flow-user' })),
  test: vi.fn(async () => ({ ...ACCEPTED, interpret_id: 'flow-interpret' })),
  submit: vi.fn(async () => ACCEPTED),
  poll: vi.fn(async () => ACCEPTED),
  runLocal: vi.fn(async () => ACCEPTED),
  format: vi.fn(async (p: { lang: string; code: string }) => p.code),
  loginCaptureStatus: vi.fn(async () => ({ active: false, expiresAt: null })),
};

const realOS = Platform.OS;

beforeEach(() => {
  useRunnerSettingStore.setState({ runner: 'backend' });
  useLeetCodeAuthStore.setState({ isLoggedIn: false, username: null });
  useUnsavedChangesRequestStore.getState().clear();
  useCodeHistoryStore.setState({ snapshots: [] });
  useNativeHeaderStore.setState({ enabled: true });
});
afterEach(() => {
  (Platform as { OS: string }).OS = realOS;
  useRunnerSettingStore.setState({ runner: DEFAULT_RUNNER });
});

type Deferred = { runner: CodeRunnerPort; finish: () => void };

function pendingRunner(): Deferred {
  let release: (response: RunResponse) => void = () => {};
  const waiting = new Promise<RunResponse>((resolve) => {
    release = resolve;
  });
  return { runner: { run: () => waiting }, finish: () => release(ACCEPTED) };
}

// The route's native modules load on the web platform, so iOS comes on once the screen is up and a store write makes the bar re-render into the native one.
async function openEditor(platform: 'ios' | 'web', runner?: CodeRunnerPort, localDrafts = false): Promise<FlowSession> {
  setStackHeadersRendered(true);
  if (platform === 'ios') useNativeHeaderStore.setState({ enabled: false });
  const ports: LeetCodePortOverrides = {
    gateway,
    voice: createFakeVoiceEditTransport() as unknown as VoiceEditTransportPort,
    audio: createFakeAudioRecorder(),
    ...(runner ? { runner } : {}),
  };
  if (localDrafts) (Platform as { OS: string }).OS = 'ios';
  const session = await app.render('/leetcode/two-sum', { overrides: { leetcode: ports } });
  if (platform === 'ios') {
    (Platform as { OS: string }).OS = 'ios';
    setLiquidGlass(true);
    await act(async () => useNativeHeaderStore.setState({ enabled: true }));
  }
  return session;
}

// The platform's glass bar is the design system's: only the Tamagui skin hands the header to it.
describe.runIf(flowSkin === 'tamagui')('the problem editor header on the native twin', () => {
  it('given iOS with Liquid Glass and the setting on, when the editor opens, then the native bar shows the workspace controls', async () => {
    await openEditor('ios');

    expect(screen.getByTestId('NativeHeaderItem-Back to the problem list').getAttribute('data-shares-background')).toBe('false');
    expect(screen.queryByTestId('ScreenHeaderGlassTitle')).toBeNull();
    expect(screen.getByTestId('ProblemEditorMenuButton').textContent).toContain('Saved');
    expect(screen.getByTestId('NativeHeaderItem-Language').getAttribute('data-shares-background')).toBe('true');
    expect(screen.getByTestId('NativeHeaderItem-Editor settings').getAttribute('data-shares-background')).toBe('true');
    expect(screen.queryByTestId('ProblemEditorHeader')).toBeNull();
  });

  it('given the native bar, when a setting is selected, then its menu closes and More has no Format row', async () => {
    await openEditor('ios');

    await userEvent.click(screen.getByTestId('NativeHeaderItem-Editor settings'));
    const menu = await waitFor(() => screen.getByTestId('NativeHeaderMenu-Editor settings'));

    expect(within(menu).getByTestId('NativeHeaderMenuItem-Font size: 14px')).toBeTruthy();
    expect(within(menu).getByTestId('NativeHeaderMenuItem-Symbol Bar')).toBeTruthy();
    await userEvent.click(within(menu).getByTestId('NativeHeaderMenuItem-Line wrap'));
    expect(screen.queryByTestId('NativeHeaderMenu-Editor settings')).toBeNull();
    await userEvent.click(screen.getByTestId('ProblemEditorMenuButton'));
    const menuContent = await screen.findByTestId('ProblemEditorMenuButtonContent');
    expect(within(menuContent).queryByTestId('EditorSettingsFormat')).toBeNull();
    expect(within(menuContent).getByTestId('ProblemEditorMenuHistory')).toBeTruthy();
  });

  it('given a run in flight, when it finishes, then the busy piece shows only while it runs', async () => {
    const run = pendingRunner();
    await openEditor('ios', run.runner);
    const busy = () => screen.queryAllByTestId('NativeHeaderCustom').some((item) => within(item).queryByLabelText('Working'));
    expect(busy()).toBe(false);

    await userEvent.click(screen.getByTestId('ConsoleBarSubmit'));

    await waitFor(() => expect(busy()).toBe(true));
    await act(async () => run.finish());
    await waitFor(() => expect(busy()).toBe(false));
  });

  it('given the editor, when Back arrives after Info, then only the description opens', async () => {
    await openEditor('ios');

    await userEvent.click(screen.getByTestId('ProblemEditorMenuButton'));
    await userEvent.click(await screen.findByTestId('ProblemEditorInfoButton'));
    await userEvent.click(screen.getByTestId('NativeHeaderItem-Back to the problem list'));

    expect(routerHarness().pushes()).toEqual(['/leetcode/two-sum/description']);
    expect(routerHarness().calls()).toEqual([['push', '/leetcode/two-sum/description']]);
  });

  it('given a clean buffer, when Back is tapped twice, then the editor leaves once', async () => {
    await openEditor('ios');
    const back = screen.getByTestId('NativeHeaderItem-Back to the problem list');
    await userEvent.click(back);
    await userEvent.click(back);
    expect(routerHarness().calls()).toEqual([['back']]);
  });

  it('given an edited iOS draft, when the editor is unmounted and reopened, then it restores the edited code', async () => {
    await AsyncStorage.removeItem('leetcode-draft:two-sum:python3');
    const first = await openEditor('ios', undefined, true);
    const editor = await first.editor();
    await editor.select(0, editor.text().length);
    await editor.type('print("saved draft")');
    await waitFor(() => expect(editor.text()).toBe('print("saved draft")'));
    first.unmount();

    const reopened = await openEditor('ios', undefined, true);
    expect((await reopened.editor()).text()).toBe('print("saved draft")');
    await AsyncStorage.removeItem('leetcode-draft:two-sum:python3');
  });

  it('given the setting on on web, when a run is in flight, then the shared workspace header shows the spinner', async () => {
    const run = pendingRunner();
    await openEditor('web', run.runner);

    expect(screen.getByTestId('ProblemEditorHeaderGroup0')).toBeTruthy();
    expect(within(screen.getByTestId('ProblemEditorHeaderGroup0')).getByTestId('EditorSettingsButton')).toBeTruthy();
    expect(screen.getByTestId('ProblemEditorMenuButton')).toBeTruthy();
    const header = within(screen.getByTestId('ProblemEditorHeader'));
    expect(header.queryByLabelText('Working')).toBeNull();

    await userEvent.click(screen.getByTestId('ConsoleBarSubmit'));

    await waitFor(() => expect(header.getByLabelText('Working')).toBeTruthy());
    await act(async () => run.finish());
    await waitFor(() => expect(header.queryByLabelText('Working')).toBeNull());
  });
});
