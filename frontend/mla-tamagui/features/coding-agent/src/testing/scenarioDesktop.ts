import type { T3Conversation, T3MobilePort, T3Snapshot } from '../domain/t3Mobile';
import type { WorkspaceCatalog } from '../domain/workspaceCatalog';
import { createDesktopDouble, thread } from './desktopPort';

const MINUTE = 60_000;
const PICTURE = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="320" height="200"><rect width="320" height="200" fill="#1f6feb"/><rect x="24" y="24" width="272" height="40" rx="8" fill="#fff" opacity=".9"/><rect x="24" y="80" width="180" height="96" rx="8" fill="#fff" opacity=".6"/></svg>')}`;

const checkouts: WorkspaceCatalog['checkouts'] = [
  { id: 'repo::/fixture', name: 'Mobile checkout', branch: 'feature/selection', main: false, directory: '/work/mobile-app', workspaceStatus: 'in-progress', pinned: true },
  { id: 'repo::/parser', name: 'Parser fix', branch: 'fix/parser', main: false, directory: '/work/parser', workspaceStatus: 'in-progress', unread: true },
  { id: 'repo::/main', name: 'mobile-app', branch: 'main', main: true, directory: '/work/main', workspaceStatus: 'done' },
];

export const chat: T3Snapshot = {
  thread,
  messages: [
    { id: 'ask', role: 'user', text: 'Review the changed files. The selection jumps when a sheet closes.', attachments: [{ id: 'shot', type: 'image', name: 'selection.png', mimeType: 'image/png' }] },
    { id: 'answer', role: 'assistant', runId: 'run-1', text: 'The editor loses its range because the sheet takes focus first.\n\n- `useSelection` stores the range **after** the blur\n- the sheet restores focus to the page, not to the editor\n\n```ts\nconst range = editor.selection();\nsheet.onClose(() => editor.select(range));\n```\n\nI can store the range before the sheet opens. Shall I make the change?' },
  ],
  runs: [{ id: 'run-1', status: 'completed', userMessageId: 'ask' }],
  turnItems: [
    { id: 'read-1', type: 'command_execution', name: 'read', runId: 'run-1', input: 'src/editor/selection.ts', output: '42 lines', status: 'completed' },
    { id: 'run-1', type: 'command_execution', name: 'bash', runId: 'run-1', input: 'git diff --stat', output: ' 3 files changed', status: 'completed' },
  ],
  toolTextOffsets: { 'read-1': 0, 'run-1': 0 },
};

/** The desktop double with three workspaces, agents in several stages and one reviewed chat. */
export function createScenarioDesktop(shown: T3Snapshot = chat, session: Partial<T3Conversation> = {}): T3MobilePort {
  const desktop = createDesktopDouble();
  const agent = (threadId: string, title: string, workspace: string, status: 'working' | 'waiting' | 'done', minutes: number, unread = false) =>
    ({ threadId, title, workspace, status, unread, updatedAt: Date.now() - minutes * MINUTE, clearable: status === 'done' });
  return {
    ...desktop,
    home: async () => ({ host: { name: 'Fixture Mac', os: 'darwin' }, worktreeCount: checkouts.length }),
    workspaces: async () => ({ host: { name: 'Fixture Mac', os: 'darwin' }, repo: 'mobile-app', checkouts }),
    workspaceStatuses: async () => [{ id: 'in-progress', label: 'In progress' }, { id: 'done', label: 'Done' }],
    agents: async () => ({
      repo: 'mobile-app',
      checkouts: Object.fromEntries(checkouts.map(({ id, name }) => [id, { id, name }])),
      agents: [
        agent(thread.id, thread.title, 'repo::/fixture', 'waiting', 2, true),
        agent('thread-43', 'Fix the parser', 'repo::/parser', 'working', 6),
        agent('thread-45', 'Update the changelog', 'repo::/main', 'done', 90),
      ],
    }),
    threadCheckout: async () => checkouts[0]!,
    checkoutPullRequest: async () => ({ branch: 'feature/selection', pullRequest: {
      number: 42, title: 'Keep the selection when a sheet closes', state: 'open', draft: false, base: 'main', head: 'feature/selection', author: 'fixture',
      url: 'https://fixture.invalid/pull/42', description: 'Stores the range before the sheet opens.', mergeable: 'MERGEABLE', reviewDecision: null,
      files: 2, additions: 18, deletions: 4, checks: { passing: 6, failing: 0, pending: 1 },
    } }),
    checkoutBranches: async () => ({ current: 'feature/selection', branches: ['feature/selection', 'fix/parser', 'main'], truncated: false }),
    checkoutChanges: async () => ({ branch: 'feature/selection', head: 'b'.repeat(40), comparison: { base: 'main', baseOid: 'a'.repeat(40), ahead: 2, limited: false, files: [
      { path: 'src/editor/selection.ts', status: 'modified', additions: 14, deletions: 4, binary: false },
      { path: 'src/editor/selection.test.ts', status: 'added', additions: 4, deletions: 0, binary: false },
    ] } }),
    checkoutHistory: async () => ({ branch: 'feature/selection', head: 'b'.repeat(40), nextOffset: null, commits: [
      { sha: 'b'.repeat(40), shortSha: 'bbbbbbb', subject: 'Keep the selection when a sheet closes', author: 'Fixture', authoredAtMs: Date.now() - 30 * MINUTE, parent: 'c'.repeat(40) },
      { sha: 'c'.repeat(40), shortSha: 'ccccccc', subject: 'Read the range before the blur', author: 'Fixture', authoredAtMs: Date.now() - 95 * MINUTE, parent: null },
    ] }),
    open: async (pair, id, update, disconnected) => {
      const conversation = await desktop.open(pair, id, () => undefined, disconnected);
      update(shown);
      return { ...conversation, resolveImage: async () => ({ uri: PICTURE, expiresAt: Date.now() + 60 * MINUTE }), ...session };
    },
  };
}
