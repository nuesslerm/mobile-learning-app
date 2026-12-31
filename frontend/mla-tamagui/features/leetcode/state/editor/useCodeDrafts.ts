import { Logger } from '@lib/logging';
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useCallback, useMemo } from 'react';

import { useLeetCode, type LeetCode } from '../useCases';

export type DraftStatus = 'saved' | 'saving' | 'unsaved';

export type CodeDraftSession = {
  read: (language: string) => string | undefined;
  save: (language: string, code: string | null) => void;
  status: (language: string) => DraftStatus;
};

type Draft = { code: string | null; status: DraftStatus; writeId?: symbol };
type Drafts = Partial<Record<string, Draft>>;

function codeDraftQuery(run: LeetCode['run'], problemId: string | undefined, languages: readonly string[]) {
  return queryOptions({
    queryKey: ['leetcode', 'code-drafts', problemId, languages] as const,
    enabled: problemId !== undefined,
    networkMode: 'always',
    staleTime: Infinity,
    queryFn: async (): Promise<Drafts> => {
      if (problemId === undefined) return {};
      try {
        const kept = await run({ kind: 'LoadCodeDrafts', problemId, languages });
        return Object.fromEntries(Object.entries(kept).map(([language, code]) => [language, { code, status: 'saved' as const }]));
      } catch (error) {
        Logger.withError(error).error('leetcode.draft.read_failed');
        throw error;
      }
    },
  });
}

type DraftWrite = {
  key: ReturnType<typeof codeDraftQuery>['queryKey'];
  problemId: string;
  language: string;
  code: string | null;
  id: symbol;
};

export function useCodeDrafts(problemId: string | undefined, languages: readonly string[]) {
  const { run } = useLeetCode();
  const client = useQueryClient();
  const options = useMemo(() => codeDraftQuery(run, problemId, languages), [run, problemId, languages]);
  const { data, isPending } = useQuery(options);
  const key = options.queryKey;

  const settle = (write: DraftWrite, status: DraftStatus) => {
    client.setQueryData(write.key, (previous) => {
      const current = previous?.[write.language];
      if (!current || current.writeId !== write.id) return previous;
      return { ...previous, [write.language]: { code: current.code, status } };
    });
  };
  const { mutate } = useMutation({
    networkMode: 'always',
    scope: { id: `leetcode:code-drafts:${problemId}` },
    mutationFn: ({ problemId: id, language, code }: DraftWrite) => run({ kind: 'SaveCodeDraft', problemId: id, language, code }),
    onSuccess: (_, write) => settle(write, 'saved'),
    onError: (error, write) => {
      Logger.withError(error).error('leetcode.draft.write_failed');
      settle(write, 'unsaved');
    },
  });

  const getDraft = useCallback((language: string) => client.getQueryData(key)?.[language], [client, key]);
  const read = useCallback((language: string) => getDraft(language)?.code ?? undefined, [getDraft]);
  const save = useCallback((language: string, code: string | null) => {
    if (problemId === undefined || !client.getQueryData(key)) return;
    const id = Symbol();
    const draft: Draft = { code, status: 'saving', writeId: id };
    client.setQueryData(key, (previous) => ({ ...previous, [language]: draft }));
    mutate({ key, problemId, language, code, id });
  }, [client, key, mutate, problemId]);

  const session: CodeDraftSession | undefined = data === undefined
    ? undefined
    : { read, save, status: (language) => getDraft(language)?.status ?? 'saved' };
  return { session, loading: problemId !== undefined && isPending };
}
