import { Logger } from '@lib/logging';
import { queryOptions, useQueries, useQuery } from '@tanstack/react-query';

import type { ComposerOptionsProps, ComposerSuggestions, SessionHeaderProps } from '../../ports/ChatComponents';

type FileSource = NonNullable<SessionHeaderProps['files']>;
const identities = new WeakMap<object, number>();
let nextIdentity = 0;

function identity(source: object) {
  const known = identities.get(source);
  if (known !== undefined) return known;
  const id = ++nextIdentity;
  identities.set(source, id);
  return id;
}

async function read<T>(load: () => Promise<T>, event: string) {
  try {
    return await load();
  } catch (error) {
    Logger.withError(error).warn(event);
    throw error;
  }
}

function waitForTyping(delay: number, signal: AbortSignal) {
  return new Promise<void>((resolve, reject) => {
    const cancel = () => {
      clearTimeout(timer);
      reject(signal.reason);
    };
    const timer = setTimeout(() => {
      signal.removeEventListener('abort', cancel);
      resolve();
    }, delay);
    if (signal.aborted) cancel();
    else signal.addEventListener('abort', cancel, { once: true });
  });
}

function composerSuggestionsQuery(source: ComposerSuggestions, files: boolean, text: string) {
  return queryOptions({
    queryKey: ['skin', 'composer-suggestions', identity(source), files, text],
    queryFn: async ({ signal }) => {
      if (files && text) await waitForTyping(120, signal);
      return files
        ? read(() => source.files(text), 'skin.composer_files_failed')
        : read(() => source.catalog(), 'skin.composer_catalog_failed');
    },
    retry: false,
    refetchOnWindowFocus: false,
  });
}

export function useComposerSuggestions(source: ComposerSuggestions, files: boolean, text: string) {
  return useQuery(composerSuggestionsQuery(source, files, text));
}

function composerModelsQuery(load: ComposerOptionsProps['loadModels'], visible: boolean) {
  return queryOptions({
    queryKey: ['skin', 'composer-models', identity(load)],
    queryFn: () => read(load, 'skin.composer_models_failed'),
    enabled: visible,
    retry: false,
    refetchOnWindowFocus: false,
  });
}

export function useComposerModels(load: ComposerOptionsProps['loadModels'], visible: boolean) {
  return useQuery(composerModelsQuery(load, visible));
}

function workspaceFolderQuery(source: FileSource, path: string) {
  return queryOptions({
    queryKey: ['skin', 'workspace-folder', identity(source), path],
    queryFn: () => read(() => source.listDirectory(path), 'skin.workspace_directory_failed'),
    retry: false,
    refetchOnWindowFocus: false,
  });
}

export function useWorkspaceFolders(source: FileSource, paths: readonly string[]) {
  return useQueries({ queries: paths.map((path) => workspaceFolderQuery(source, path)) });
}

function workspaceFileQuery(source: FileSource, path: string) {
  return queryOptions({
    queryKey: ['skin', 'workspace-file', identity(source), path],
    queryFn: () => read(() => source.readFile(path), 'skin.workspace_file_failed'),
    retry: false,
    refetchOnWindowFocus: false,
  });
}

export function useWorkspaceFile(source: FileSource, path: string) {
  return useQuery(workspaceFileQuery(source, path));
}
