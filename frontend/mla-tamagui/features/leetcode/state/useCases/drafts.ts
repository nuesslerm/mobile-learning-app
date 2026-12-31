import type { Handler, Message } from '@lib/use-case';

import type { LeetCodePorts } from '../../domain/ports';

type Drafts = Pick<LeetCodePorts, 'codeDrafts'>;

/** The code kept for a problem, by language; null where none was kept. */
export type LoadCodeDrafts = Message<'LoadCodeDrafts', Promise<Record<string, string | null>>> & { problemId: string; languages: readonly string[] };
export const loadCodeDraftsHandler: Handler<LoadCodeDrafts, Drafts> = async ({ problemId, languages }, { codeDrafts }) =>
  Object.fromEntries(await Promise.all(languages.map(async (language) => [language, await codeDrafts.read(problemId, language)] as const)));

export type SaveCodeDraft = Message<'SaveCodeDraft', Promise<void>> & { problemId: string; language: string; code: string | null };
export const saveCodeDraftHandler: Handler<SaveCodeDraft, Drafts> = ({ problemId, language, code }, { codeDrafts }) =>
  codeDrafts.write(problemId, language, code);
