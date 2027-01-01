import type { NoteDraft, WorkspaceLayout, WorkspaceTabsPort } from '../domain/workspaceTabs/tabs';

/** A desktop with no open tab and one note; its terminal and browser say one thing and then stay silent. */
export function createWorkspaceTabsDouble(): WorkspaceTabsPort {
  let layout: WorkspaceLayout = { checkout: 'repo::/fixture', directory: '/fixture', threadId: 'scope', active: null, tabs: [] };
  let note = '# Plan';
  let kept: NoteDraft | null = null;
  return {
    async layout(_pair, _checkout, action) {
      if (action?.action === 'create') {
        const tab = { id: action.id, kind: action.kind, resource: action.id, title: action.kind };
        layout = { ...layout, active: tab.id, tabs: [...layout.tabs, tab] };
      }
      return layout;
    },
    agents: async () => [{ id: 'codex', name: 'Codex', model: 'default' }],
    startAgent: async () => 'thread-44',
    read: async (_pair, _checkout, path) => ({ path, content: note }),
    async save(_pair, _checkout, path, draft) {
      note = draft.content;
      return { path, content: note };
    },
    draft: async () => kept,
    async keepDraft(_pair, _checkout, _path, draft) { kept = draft; },
    async terminal(_pair, _layout, _tab, output) {
      output('$ ', true);
      return { write() {}, resize() {}, close() {} };
    },
    async browser(_pair, _layout, _tab, frame) {
      frame('data:image/png;base64,');
      return { click() {}, wheel() {}, reload() {}, text() {}, key() {}, navigate() {}, inspect() {}, history() {}, resize() {}, close() {} };
    },
    terminalImage: async () => '/fixture/image.jpg',
    transcribe: async () => 'list the files',
  };
}
