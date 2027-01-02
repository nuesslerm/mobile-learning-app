import type { CheckoutPullRequest } from '../domain/checkoutHistory';
import type { T3MobilePort, T3Snapshot } from '../domain/t3Mobile';

export const pair = { endpoint: 'https://fixture.invalid', token: 'fixture-token' };
export const thread = {
  providerInstanceId: 'opencode',
  runtimeMode: 'approval-required' as const,
  id: 'thread-42',
  projectId: 'project',
  title: 'Review the changed files',
};

/** A desktop that holds one chat in one workspace and answers every prompt. */
export function createDesktopDouble(openTab: (id: string) => Promise<void> = async () => {}) {
  let messages: T3Snapshot['messages'] = [];
  let preferences: Awaited<ReturnType<T3MobilePort['workspacePreferences']>> = {
    groupBy:'repo', sortBy:'recent', projectOrderBy:'manual', cardLayout:'detailed',
    worktreeCardProperties:['pr','ports'],agentActivityDisplayMode:'compact',
    filters:{hideSleepingWorkspaces:false,alwaysShowDefaultBranchWorkspace:true,hideDefaultBranchWorkspace:false,hideAutomationGeneratedWorkspaces:false,
      hideCliCreatedWorkspaces:false,hideDetachedHeadWorkspaces:false,hideWorkspacesFromOtherDevices:false,filterRepoIds:[],visibleHostIds:null},
  };
  const collapsedGroups = new Set<string>();
  const port: T3MobilePort = {
    workspaceDisclosure: async () => [...collapsedGroups],
    setWorkspaceDisclosure: async (_pair, key, collapsed) => {
      if (collapsed) collapsedGroups.add(key);
      else collapsedGroups.delete(key);
      return [...collapsedGroups];
    },
    workspacePreferences: async () => preferences,
    saveWorkspacePreferences: async (_pair,patch) => {
      preferences={...preferences,...patch,filters:{...preferences.filters,...patch.filters}};
      return preferences;
    },
    restore: async () => pair,
    sessionContext: async () => ({
      workspace: 'Mobile checkout',
      sessions: [thread, {id: 'thread-43', title: 'Fix the parser', needsProjection: true}],
    }),
    pair: async () => pair,
    home: async () => ({ host: { name: 'Fixture Mac', os: 'darwin' }, worktreeCount: 1 }),
    workspaceStatuses: async () => [{ id: 'in-progress', label: 'In progress' }],
    workspaces: async () => ({host:{name:'Fixture Mac',os:'darwin'}, repo:'Fixture repository',
      checkouts:[{id:'repo::/fixture', name:'Mobile checkout', branch:null, main:false}]}),
    editWorkspace: async (_pair, id, edit) => ({id, name: 'displayName' in edit ? edit.displayName || 'Mobile checkout' : 'Mobile checkout', branch:null,main:false,
      automaticName:'Mobile checkout', pinned:'isPinned' in edit && edit.isPinned, unread:'isUnread' in edit && edit.isUnread}),
    agents: async () => ({repo:'Fixture repository', checkouts:{}, agents:[]}),
    threadCheckout: async () => ({ id:'repo::/fixture', name:'Mobile checkout', branch:null, main:false }),
    linkCheckoutPullRequest: async (_pair:typeof pair, _id:string, _number:number): Promise<CheckoutPullRequest> => ({ branch:'feature', pullRequest:null }),
    checkoutPullRequest: async (): Promise<CheckoutPullRequest> => ({ branch:'feature', pullRequest:null }),
    checkoutBranches: async () => ({ current: null, branches: [], truncated: false }),
    switchCheckoutBranch: async (_pair, _id, branch) => ({ branch, head: 'a'.repeat(40) }),
    checkoutChanges: async () => ({branch:null,head:null,comparison:null}),
    checkoutFile: async () => ({kind:'text',original:null,modified:'created'}),
    checkoutCommit: async () => ({body:'', initial:true, files:[], limited:false}),
    checkoutHistory: async () => ({ head: null, branch: null, commits: [], nextOffset: null }),
    checkoutSessions: async () => ({active:thread.id, sessions:[thread]}),
    shell: async () => ({
      projects: [{ id: 'project', title: 'Fixture repository' }],
      threads: [thread],
    }),
    open: async (_pair, _id, update) => {
      update({ thread, messages });
      return {
        files: async () => [],
        listDirectory: async () => ({entries: [], truncated: false}),
        readFile: async () => ({contents: '', truncated: false}),
        catalog: async () => [],
        models: async () => [{ slug: 'default', name: 'Default' }],
        async setModel() {},
        async setRuntimeMode() {},
        async reorderQueuedRun() {},
        async resumeQueue() {},
        openTab,
        close() {},
        async resolveImage() {
          throw new Error('No fixture image');
        },
        async send(id, text) {
          messages = [
            ...messages,
            { id, role: 'user', text },
            { id: 'answer', role: 'assistant', text: 'Ready to review.' },
          ];
          update({ thread, messages });
        },
      };
    },
    newId: () => 'new-message',
  };
  return port;
}
