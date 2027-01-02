import type { ComponentType } from 'react';
import { createFlowApp, flowSkin, screen, waitFor } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

const app = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../../../app/**/*.tsx'),
  routesRoot: '../../../../app/',
  includeRootLayout: true,
});

type Words = { item: string; state: string; shows: string[]; hides?: string[] };

/** Everything a reader is told on the page: its words, what its fields hold or ask for, and the names of its controls. */
function told(): string {
  const all = Array.from(document.body.querySelectorAll('*'));
  const fields = all.filter((node): node is HTMLInputElement => node instanceof HTMLInputElement || node instanceof HTMLTextAreaElement);
  return [document.body.textContent, ...fields.flatMap((field) => [field.value, field.placeholder]), ...all.map((node) => node.getAttribute('aria-label'))].filter(Boolean).join('\n');
}

const CHAT: Words[] = [
  { item: 'chat-tool-activity', state: 'finished', shows: ['Read 3 files · Ran pnpm test'], hides: ['src/feed/ThreadFeed.tsx'] },
  { item: 'chat-tool-activity', state: 'working', shows: ['Reading src/feed/ThreadFeed.tsx'] },
  { item: 'chat-tool-activity', state: 'opened', shows: ['Read 3 files · Ran pnpm test', 'Bash'] },
  { item: 'chat-surface', state: 'conversation', shows: ['Why is the resume test flaky?', 'still flushing', 'vi.waitFor'] },
  { item: 'chat-image', state: 'loaded', shows: ['chart.png'] },
  { item: 'chat-image', state: 'unavailable', shows: ['🖼 chart.png'] },
  { item: 'chat-image-viewer', state: 'open', shows: ['Close image', 'Image actions'], hides: ['Save'] },
  { item: 'chat-text-preview', state: 'default', shows: ['Why is the resume test flaky?', 'still flushing'] },
  { item: 'composer-suggestion-list', state: 'commands-and-skills', shows: ['/review', '/compact', '/simplify'] },
  { item: 'composer-suggestion-list', state: 'files', shows: ['ThreadFeed.tsx'] },
];

const WORKSPACES: Words[] = [
  { item: 'host-workspace-list', state: 'grouped', shows: ['Studio Mac', 'fix/resume-test', 'feed/pinned-rows', 'mobile-app'] },
  { item: 'host-workspace-list', state: 'offline', shows: ['Studio Mac is offline.'] },
  { item: 'host-workspace-list', state: 'empty', shows: ['Create a workspace to start an agent.', 'New workspace'], hides: ['fix/resume-test'] },
  { item: 'source-control', state: 'changes', shows: ['ThreadFeed.tsx', 'fix/resume-test'] },
  { item: 'source-control', state: 'pull-request', shows: ['Keep the feed pinned to its last row', '42'] },
  { item: 'source-control', state: 'commits', shows: ['Show the pending approval above the composer'] },
  { item: 'source-control', state: 'commit', shows: ['The feed waits for the stream to finish.', 'Sep 1, 2026'] },
  { item: 'source-control', state: 'file-review', shows: ['const first = await run();'] },
  { item: 'workspace-actions', state: 'open', shows: ['fix/resume-test', 'Rename', 'Pin', 'Mark Unread'] },
  { item: 'workspace-actions', state: 'pinned-and-unread', shows: ['Unpin', 'Mark Read'] },
  { item: 'workspace-actions', state: 'statuses', shows: ['Working', 'In review', 'Done'] },
  { item: 'workspace-options', state: 'closed', shows: [], hides: ['Show archived'] },
  { item: 'workspace-options', state: 'open', shows: ['Project', 'Status', 'Show archived', 'Recent'] },
  { item: 'workspace-options', state: 'page', shows: ['Sort', 'The last one worked in comes first', 'Name'], hides: ['Show archived'] },
  { item: 'new-tab-sheet', state: 'open', shows: ['Claude', 'Codex', 'OpenCode', 'Terminal', 'Browser'] },
  { item: 'session-tabs-sheet', state: 'open', shows: ['Fix the flaky resume test', 'Terminal'], hides: ['Try again'] },
  { item: 'session-tabs-sheet', state: 'failed', shows: ['Could not load the tabs.', 'Try again'] },
  { item: 'workspace-tab-control', state: 'terminal', shows: ['Esc'] },
  { item: 'workspace-tab-text', state: 'default', shows: ['localhost:3000'] },
  { item: 'workspace-tab-input', state: 'default', shows: ['ls -la'] },
];

const HOME: Words[] = [
  { item: 'home-tab-header', state: 'title', shows: ['Agents'], hides: ['Search'] },
  { item: 'home-tab-header', state: 'with-actions', shows: ['Agents', 'Search', 'Options'] },
  { item: 'home-tab-header', state: 'with-menu-and-actions', shows: ['Open menu', 'Agents', 'Search', 'Options'] },
  { item: 'home-tab-bar', state: 'default', shows: ['Feed', 'Bots', 'Agents', 'Usage', 'Automations'] },
  { item: 'home-tab-bar', state: 'with-badge', shows: ['Agents', '2'] },
  { item: 'home-empty-state', state: 'title', shows: ['No automations yet'], hides: ['on the desktop appear here'] },
  { item: 'home-empty-state', state: 'with-message', shows: ['Automations you create on the desktop appear here.'] },
  { item: 'home-agent-section', state: 'every-status', shows: ['Fix the flaky resume test', 'Wants to run pnpm test', 'Needs a sign-in', 'Raise the API timeouts', 'Typecheck failed', 'Write the runbook'] },
  { item: 'home-search-field', state: 'empty', shows: ['Search agents'], hides: ['resume'] },
  { item: 'home-search-field', state: 'filled', shows: ['resume'] },
  { item: 'home-surface', state: 'agents', shows: ['Agents', 'Fix the flaky resume test', 'Automations'] },
  { item: 'home-action-sheet', state: 'open', shows: ['All agents', 'Unread only', 'Archive finished'] },
];

const SETTINGS: Words[] = [
  { item: 'home-settings-row', state: 'with-value', shows: ['Font', 'Menlo'] },
  { item: 'home-settings-row', state: 'with-action', shows: ['Version', 'Update'] },
  { item: 'home-settings-group', state: 'with-icons', shows: ['Appearance', 'Terminal', 'Notifications'] },
  { item: 'home-settings-note', state: 'default', shows: ['Pinch in a chat to change its text size'] },
  { item: 'home-settings-section-title', state: 'default', shows: ['TEXT'] },
  { item: 'home-settings-screen', state: 'default', shows: ['Settings', 'Appearance', 'System', 'Serif', 'Pinch in a chat'] },
];

const PAIRING: Words[] = [
  { item: 'paired-desktops', state: 'none', shows: [], hides: ['Studio Mac'] },
  { item: 'paired-desktops', state: 'online', shows: ['Studio Mac', '3 workspaces · 2 agents working'] },
  { item: 'paired-desktops', state: 'offline', shows: ['Studio Mac', 'Last seen 2 hours ago'] },
  { item: 'pairing-screen', state: 'asks-for-camera', shows: ['Pair with desktop', 'Paste code instead'] },
  { item: 'pairing-screen', state: 'camera-refused', shows: ['Camera Access Disabled', 'Open Settings'] },
  { item: 'pairing-screen', state: 'connecting', shows: ['Connecting'] },
  { item: 'pairing-screen', state: 'failed', shows: ['This code has expired. Make a new one on the desktop.'] },
  { item: 'pair-desktop-button', state: 'default', shows: ['Pair desktop'] },
  { item: 'unpaired-home', state: 'default', shows: ['Connect your desktop', 'Open the desktop app', 'Scan the code', 'Pair desktop'] },
  { item: 'onboarding-choice', state: 'primary', shows: ['Continue'] },
  { item: 'notification-choices', state: 'default', shows: ['Enable agent notifications', 'Skip notifications for now'] },
];

describe(`showcase of the app's own screens and parts (${flowSkin})`, () => {
  it.each([...CHAT, ...WORKSPACES, ...HOME, ...SETTINGS, ...PAIRING])(
    'Given $item in the state $state, When it opens in isolated mode, Then it says what the state is about and nothing of the others',
    async ({ item, state, shows, hides = [] }) => {
      await app.render('/showcase', { search: { item, state } });

      await screen.findByTestId('ShowcaseSpecimen');
      await waitFor(() => {
        for (const text of shows) expect(told()).toContain(text);
      });
      for (const text of hides) expect(told()).not.toContain(text);
    }
  );

  it('Given a settings row with a switch, When each of its two states opens in isolated mode, Then the switch is on in one alone', async () => {
    const checked: boolean[] = [];
    for (const state of ['switch-off', 'switch-on']) {
      const session = await app.render('/showcase', { search: { item: 'home-settings-row', state } });
      const control = (await screen.findByTestId('ShowcaseSpecimen')).querySelector('[role="switch"]') as HTMLInputElement;
      checked.push(control.checked ?? control.getAttribute('aria-checked') === 'true');
      session.unmount();
    }
    expect(checked).toEqual([false, true]);
  });
});
