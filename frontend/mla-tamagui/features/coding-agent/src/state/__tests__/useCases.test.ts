import { bindUseCases } from '@lib/use-case';
import { traceUseCases } from '@lib/use-case/testing';
import { CommandId, ThreadId } from '@app/remote-chat-agent-contracts/orchestration';
import { expect, it, vi } from 'vitest';

import { CheckoutHeadChanged } from '../../domain/checkoutHistory';
import { createFixtureDispatchRunsGateway, FIXTURE_DISPATCH_RUN_IDS } from '../../testing';
import { createDesktopDouble, pair, thread } from '../../testing/desktopPort';
import { createFixturePorts } from '../../testing/fixturePorts';
import { createWorkspaceTabsDouble } from '../../testing/workspaceTabsPort';
import { codingAgentHandlers } from '../useCases';
import { FakeGateway } from '../../testing/fakeGateway';

const chatText = { size: 14, font: 'mono', lineSpacing: 'compact' } as const;
const signal = new AbortController().signal;

it('Given bound use cases, When each is run, Then each is in the trace under its own name', async () => {
  // Given the use cases of the coding agent on ports in memory, and an update channel that is down
  const trace = traceUseCases();
  const share = vi.fn(async () => undefined);
  const gateway = new FakeGateway();
  const run = bindUseCases(codingAgentHandlers, {
    ...createFixturePorts(),
    t3Mobile: createDesktopDouble(),
    workspaceTabs: createWorkspaceTabsDouble(),
    imageActionsFor: () => ({ share }),
    pastePairingLink: async () => 'orca://pair',
    dispatchRuns: createFixtureDispatchRunsGateway(),
    appUpdate: { checkNow: async () => ({ status: 'available', updateId: 'u1' }), install: async () => { throw new Error('offline'); } },
  });

  // When each is run
  await run({ kind: 'SaveChatText', chatText });
  expect(await run({ kind: 'LoadChatText' })).toEqual(chatText);
  await run({ kind: 'SaveAppearance', appearance: 'light' });
  expect(await run({ kind: 'LoadAppearance' })).toBe('light');
  await run({ kind: 'SaveNotifications', enabled: true });
  expect(await run({ kind: 'LoadNotifications' })).toBe(true);
  await run({ kind: 'SaveLastUpdateCheck', at: 7 });
  expect(await run({ kind: 'LoadLastUpdateCheck' })).toBe(7);
  await run({ kind: 'SaveToken', token: 'given' });
  expect(await run({ kind: 'LoadToken' })).toBe('given');
  expect(await run({ kind: 'LoadAppInfo' })).toEqual({ version: '1.0.0', build: '1' });
  expect(await run({ kind: 'CheckForUpdate' })).toMatchObject({ updateId: 'u1' });
  await run({ kind: 'InstallUpdate', updateId: 'u1' }).catch(() => undefined);
  await run({ kind: 'OpenLink', url: 'https://example.com' });
  expect(await run({ kind: 'CopyMessage', text: 'hi' })).toBe(true);
  const actions = await run({ kind: 'LoadImageActions', image: { uri: 'a.png', name: 'a', mimeType: 'image/png' }, signal });
  await run({ kind: 'ActOnImage', actions, action: 'share' });
  expect(share).toHaveBeenCalledTimes(1);
  expect(await run({ kind: 'LoadCameraPermission' })).toMatchObject({ granted: false });
  expect(await run({ kind: 'AskForCamera' })).toMatchObject({ granted: true });
  expect(await run({ kind: 'PastePairingLink' })).toBe('orca://pair');
  expect(await run({ kind: 'ListDispatchRuns' })).not.toHaveLength(0);
  expect(await run({ kind: 'LoadDispatchRun', runId: FIXTURE_DISPATCH_RUN_IDS.running })).toMatchObject({ status: 'running' });
  expect(await run({ kind: 'ProbeServer', gateway })).toMatchObject({ selectedCli: 'opencode' });
  await run({ kind: 'SendThreadCommand', gateway, command: { type: 'thread.session.stop', commandId: CommandId.parse('c1'), threadId: ThreadId.parse('t1'), createdAt: '2026-12-31T00:00:00.000Z' } });
  expect(gateway.dispatched).toHaveLength(1);

  // And what is asked of the paired desktop: its workspaces, one chat and one checkout
  const checkout = { pair, checkoutId: 'repo::/fixture' };
  expect(await run({ kind: 'LoadPairing' })).toEqual(pair);
  expect(await run({ kind: 'PairDesktop', endpoint: pair.endpoint, code: '123456', signal })).toEqual(pair);
  expect(await run({ kind: 'LoadHome', pair, signal })).toMatchObject({ worktreeCount: 1 });
  expect(await run({ kind: 'ListAgents', pair, signal })).toMatchObject({ agents: [] });
  expect((await run({ kind: 'ListWorkspaces', pair, signal })).checkouts).toHaveLength(1);
  expect(await run({ kind: 'EditWorkspace', ...checkout, edit: { isPinned: true } })).toMatchObject({ pinned: true });
  expect(await run({ kind: 'ListWorkspaceStatuses', pair, signal })).toHaveLength(1);
  await run({ kind: 'SaveWorkspacePreferences', pair, patch: { cardLayout: 'compact' } });
  expect(await run({ kind: 'LoadWorkspacePreferences', pair, signal })).toMatchObject({ cardLayout: 'compact' });
  await run({ kind: 'CollapseGroup', pair, key: 'done', collapsed: true });
  expect(await run({ kind: 'LoadCollapsedGroups', pair, signal })).toEqual(['done']);
  expect(await run({ kind: 'ListSessions', ...checkout, signal })).toMatchObject({ active: thread.id });
  expect((await run({ kind: 'LoadSessionContext', pair, threadId: thread.id, signal })).sessions).toHaveLength(2);
  expect(await run({ kind: 'LoadThreadCheckout', ...checkout, threadId: thread.id, signal })).toMatchObject({ id: checkout.checkoutId });
  expect(await run({ kind: 'FindCheckout', threadId: undefined, checkoutId: checkout.checkoutId, signal })).toMatchObject({ state: 'ready' });
  const onSnapshot = vi.fn();
  const conversation = await run({ kind: 'OpenConversation', ...checkout, threadId: thread.id, onSnapshot, onDisconnected: vi.fn(), signal });
  expect(await run({ kind: 'ListDirectory', conversation, path: '/' })).toMatchObject({ entries: [] });
  expect(await run({ kind: 'ReadFile', conversation, path: 'a.ts' })).toMatchObject({ truncated: false });
  expect(await run({ kind: 'FindFiles', conversation, query: 'a' })).toEqual([]);
  expect(await run({ kind: 'ListCommands', conversation })).toEqual([]);
  expect(await run({ kind: 'ListModels', conversation, instanceId: 'opencode' })).toHaveLength(1);
  await run({ kind: 'SelectModel', conversation, commandId: 'c1', instanceId: 'opencode', model: 'default', option: undefined });
  await run({ kind: 'SelectRuntimeMode', conversation, commandId: 'c2', runtimeMode: 'auto' });
  await run({ kind: 'OpenChatTab', conversation, tabId: 'thread-43' });
  await run({ kind: 'SendPrompt', conversation, commandId: 'c3', text: 'Go' });
  expect(onSnapshot).toHaveBeenCalledTimes(2);
  await run({ kind: 'MoveQueuedRun', conversation, commandId: 'c4', runId: 'r2', beforeRunId: 'r1' });
  await run({ kind: 'ResumeQueue', conversation, commandId: 'c5' });
  await run({ kind: 'LoadChatImage', conversation, attachment: { id: 'i1', type: 'image', name: 'a', mimeType: 'image/png' } }).catch(() => undefined);
  expect(await run({ kind: 'LoadChanges', ...checkout, signal })).toMatchObject({ comparison: null });
  expect(await run({ kind: 'LoadCommit', ...checkout, sha: 'a', signal })).toMatchObject({ initial: true });
  expect(await run({ kind: 'LoadFileDiff', ...checkout, file: { head: 'a', path: 'a.ts' }, signal })).toMatchObject({ kind: 'text' });
  expect(await run({ kind: 'LoadHistory', ...checkout, cursor: null, signal })).toMatchObject({ continues: false });
  expect(await run({ kind: 'ListBranches', ...checkout, signal })).toMatchObject({ branches: [] });
  expect(await run({ kind: 'SwitchBranch', ...checkout, branch: 'next', signal })).toMatchObject({ branch: 'next' });
  expect(await run({ kind: 'LoadPullRequest', ...checkout, signal })).toMatchObject({ pullRequest: null });
  expect(await run({ kind: 'LinkPullRequest', ...checkout, number: 7 })).toMatchObject({ branch: 'feature' });

  // And what its workspace tabs are asked: the tabs, a note, a terminal and a browser
  const note = { ...checkout, path: 'plan.md' };
  const layout = await run({ kind: 'ChangeTabs', ...checkout, action: { action: 'create', id: 't1', kind: 'terminal' } });
  expect(await run({ kind: 'LoadTabs', ...checkout })).toEqual(layout);
  const [agent] = await run({ kind: 'ListTabAgents', pair });
  expect(await run({ kind: 'StartTabAgent', pair, layout, agent })).toBe('thread-44');
  expect(await run({ kind: 'SaveNote', ...note, draft: { previous: '# Plan', content: '# Done' } })).toMatchObject({ content: '# Done' });
  await run({ kind: 'KeepNoteDraft', ...note, draft: { previous: '# Plan', content: '# Mine' } });
  expect(await run({ kind: 'LoadNote', ...note })).toEqual({ draft: { previous: '# Plan', content: '# Mine' }, conflict: true });
  const onOutput = vi.fn();
  await run({ kind: 'OpenTerminal', pair, layout, tab: layout.tabs[0], onOutput, onError: vi.fn() });
  expect(onOutput).toHaveBeenCalledWith('$ ', true);
  const onFrame = vi.fn();
  await run({ kind: 'OpenBrowser', pair, layout, tab: layout.tabs[0], onFrame, onError: vi.fn(), onNavigation: vi.fn(), onTextFocus: undefined, pickImage: undefined, onElement: vi.fn() });
  expect(onFrame).toHaveBeenCalledTimes(1);
  expect(await run({ kind: 'PasteText' })).toBe('');
  expect(await run({ kind: 'PickImage' })).toBeNull();
  expect(await run({ kind: 'UploadTerminalImage', ...checkout, jpeg: new ArrayBuffer(1) })).toBe('/fixture/image.jpg');
  const recording = await run({ kind: 'StartDictation' });
  const wav = await run({ kind: 'StopDictation', recording });
  expect(await run({ kind: 'Transcribe', pair, wav })).toBe('list the files');
  await run({ kind: 'CancelDictation', recording });

  // Then the trace names every handler, and only the failed ones as errors
  const answered = trace.answered();
  expect(Object.keys(answered)).toEqual(Object.keys(codingAgentHandlers).sort());
  expect(Object.entries(answered).filter(([, outcomes]) => outcomes.includes('error'))).toEqual([['InstallUpdate', ['error']], ['LoadChatImage', ['error']]]);
});

it('Given a stored token, When an empty one is saved, Then no token is left', async () => {
  // Given a stored token
  const run = bindUseCases(codingAgentHandlers, { ...createFixturePorts(), t3Mobile: createDesktopDouble(), workspaceTabs: createWorkspaceTabsDouble() });
  await run({ kind: 'SaveToken', token: 'given' });

  // When an empty one is saved
  await run({ kind: 'SaveToken', token: '' });

  // Then none is stored
  expect(await run({ kind: 'LoadToken' })).toBeNull();
});

it('Given a branch that moved on, When the next page of its history is loaded, Then it starts again from the new head', async () => {
  // Given a history that refuses the cursor of an older head
  const desktop = createDesktopDouble();
  const checkoutHistory = vi.fn(desktop.checkoutHistory).mockRejectedValueOnce(new CheckoutHeadChanged());
  const run = bindUseCases(codingAgentHandlers, { ...createFixturePorts(), t3Mobile: { ...desktop, checkoutHistory }, workspaceTabs: createWorkspaceTabsDouble() });

  // When its next page is loaded
  const cursor = { head: 'old', offset: 50 };
  const { continues } = await run({ kind: 'LoadHistory', pair, checkoutId: 'repo::/fixture', cursor, signal });

  // Then the first page of the new head is read instead
  expect(continues).toBe(false);
  expect(checkoutHistory.mock.calls.map(([, , asked]) => asked)).toEqual([cursor, null]);
});
