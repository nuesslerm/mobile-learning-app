import { Logger } from '@lib/logging';

import { putInList, type LibrarySnapshot, type SavedProblemList } from './library';

const empty: LibrarySnapshot = {
  lists: [{ id: 'favorite', name: 'Favorite', description: '', private: false, problemIds: [] }],
  lastOpened: null,
};

/** The saved lists as every screen sees them: read once, then changed one write at a time. */
export function createLibraryStore({ load: read, save: write }: {
  load: () => Promise<LibrarySnapshot | null>;
  save: (library: LibrarySnapshot) => Promise<void>;
}) {
  const listeners = new Set<() => void>();
  let state = empty;
  let load: Promise<void> | undefined;
  let writes = Promise.resolve(true);
  const publish = (snapshot: LibrarySnapshot) => {
    state = snapshot;
    for (const listener of listeners) listener();
  };
  const hydrate = () => {
    load ??= read().then((snapshot) => {
      if (snapshot) publish(snapshot);
    }).catch((error: unknown) => {
      Logger.withError(error).error('leetcode.library.read_failed');
    });
    return load;
  };
  const update = (change: (previous: LibrarySnapshot) => LibrarySnapshot) => {
    writes = writes.then(async () => {
      await hydrate();
      const next = change(state);
      if (next === state) return true;
      await write(next);
      publish(next);
      return true;
    }).catch((error: unknown) => {
      Logger.withError(error).error('leetcode.library.write_failed');
      return false;
    });
    return writes;
  };
  return {
    snapshot: () => state,
    subscribe(listener: () => void) {
      listeners.add(listener);
      void hydrate();
      return () => { listeners.delete(listener); };
    },
    openProblem: (id: string) => update((previous) => ({ ...previous, lastOpened: id })),
    toggleCollection: (name: string) => update((previous) => {
      const saved = previous.savedCollections ?? [];
      return { ...previous, savedCollections: saved.includes(name) ? saved.filter((item) => item !== name) : [...saved, name] };
    }),
    save: (listId: string, problemId: string) => update((previous) => ({
      ...previous, lists: previous.lists.map((list) => list.id === listId ? putInList(list, problemId) : list),
    })),
    favorite: (problemId: string) => update((previous) => ({
      ...previous,
      lists: previous.lists.map((list) => list.id !== 'favorite' ? list : list.problemIds.includes(problemId)
        ? { ...list, problemIds: list.problemIds.filter((id) => id !== problemId) }
        : putInList(list, problemId)),
    })),
    create: (values: Omit<SavedProblemList, 'id' | 'problemIds'>) => update((previous) => ({
      ...previous,
      lists: [...previous.lists, { ...values, id: `list-${Date.now()}-${previous.lists.length}`, problemIds: [] }],
    })),
  };
}

export type LibraryStore = ReturnType<typeof createLibraryStore>;
