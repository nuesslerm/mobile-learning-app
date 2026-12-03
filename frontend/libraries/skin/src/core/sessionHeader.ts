import { useCallback, useRef, useState, type ComponentRef } from 'react';
import type { ScrollView } from 'react-native';

import type { SessionHeaderProps } from '../ports/ChatComponents';
import { useWorkspaceFile, useWorkspaceFolders } from './state/controlQueries';

export type SessionFileSource = NonNullable<SessionHeaderProps['files']>;
type Listing = Awaited<ReturnType<SessionFileSource['listDirectory']>>;
export type SessionFileEntry = Listing['entries'][number];

export type FileTreeRow =
  | { entry: SessionFileEntry; depth: number }
  | { status: string; parent: string; depth: number; retry?: boolean };

const HIDDEN = new Set(['.git', 'node_modules']);

export function fileName(path: string): string {
  return path.split('/').pop() ?? path;
}

/** A workspace's files as rows, whatever they look like: folders load when first opened, and stay open and loaded for as long as the tree is mounted. */
export function useFileTree(source: SessionFileSource) {
  const [tree, setTree] = useState(() => fileTree(source));
  if (tree.source !== source) setTree(fileTree(source));

  const { expanded, paths } = tree;
  const queries = useWorkspaceFolders(source, paths);
  const folders = new Map(paths.map((path, index) => [path, queries[index]]));

  const rows: FileTreeRow[] = [];
  function append(path: string, depth: number) {
    const folder = folders.get(path);
    if (!folder?.data) {
      const retry = folder?.isError && !folder.isFetching;
      rows.push({
        status: retry ? 'Could not load files. Try again' : 'Loading files…',
        parent: path,
        depth,
        retry,
      });
      return;
    }
    const entries = folder.data.entries
      .filter((entry) => !HIDDEN.has(fileName(entry.path)))
      .sort((a, b) =>
        a.kind === b.kind
          ? a.path.localeCompare(b.path, undefined, { numeric: true, sensitivity: 'base' })
          : a.kind === 'directory'
            ? -1
            : 1
      );
    for (const entry of entries) {
      rows.push({ entry, depth });
      if (entry.kind === 'directory' && expanded.has(entry.path)) append(entry.path, depth + 1);
    }
    if (folder.data.truncated || entries.length === 0)
      rows.push({ status: folder.data.truncated ? 'Listing truncated' : 'No files found', parent: path, depth });
  }
  append('', 0);

  const root = folders.get('');
  return {
    loading: !root?.data && (!root?.isError || root.isFetching),
    rows,
    expanded,
    load: (path: string) => void folders.get(path)?.refetch(),
    toggle(path: string) {
      setTree((current) => {
        const next = new Set(current.expanded);
        if (!next.delete(path)) next.add(path);
        const paths = current.paths.includes(path) ? current.paths : [...current.paths, path];
        return { ...current, expanded: next, paths };
      });
    },
  };
}

function fileTree(source: SessionFileSource) {
  return { source, paths: [''], expanded: new Set<string>() };
}

export function useFilePreview(source: SessionFileSource, path: string) {
  const query = useWorkspaceFile(source, path);
  return {
    file: query.data,
    failed: query.isError && !query.isFetching && !query.data,
    retry: () => void query.refetch(),
  };
}

export type SessionMenuPage = 'menu' | 'files' | 'text';

/** Where the header's "more" menu is: closed, its list, the file explorer (with the file that is open in it) or the chat text. */
export function useSessionMenu() {
  const [page, setPage] = useState<SessionMenuPage>();
  const [path, setPath] = useState('');
  return {
    page,
    setPage,
    path,
    setPath,
    back: () => {
      if (path) setPath('');
      else setPage(undefined);
    },
    close: () => {
      setPath('');
      setPage(undefined);
    },
    backLabel: path ? 'Back to files' : 'Back to chat',
  };
}

/** Keeps the picked tab in sight in a strip that scrolls sideways. */
export function useTabStrip(activeId: string | undefined) {
  const scroll = useRef<ComponentRef<typeof ScrollView>>(null);
  const positions = useRef(new Map<string, number>());
  const reveal = useCallback(() => {
    const x = activeId ? positions.current.get(activeId) : undefined;
    if (x !== undefined) scroll.current?.scrollTo({ x: Math.max(0, x - 12), animated: false });
  }, [activeId]);
  const strip = useCallback((node: ComponentRef<typeof ScrollView> | null) => {
    scroll.current = node;
    if (node) reveal();
  }, [reveal]);
  return {
    strip,
    reveal,
    place: (id: string, x: number) => {
      positions.current.set(id, x);
      if (id === activeId) reveal();
    },
  };
}

export function sessionStatus(connected: boolean, branch: string | null | undefined): string {
  return connected ? (branch ?? 'Connected') : 'Connecting…';
}

export function tabCountLabel(count: number): string {
  return count === 1 ? '1 tab' : `${count} tabs`;
}
