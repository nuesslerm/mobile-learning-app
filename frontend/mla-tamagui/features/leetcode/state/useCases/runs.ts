import { Logger } from '@lib/logging';
import type { Handler, Message } from '@lib/use-case';

import type { ErrorCheckpoint } from '../../domain/editor/errorJump';
import type { LeetCodePorts, RunCodeParams } from '../../domain/ports';
import type { RunResponse } from '../../domain/run/execution';
import type { RunEditor } from '../../domain/run/runEditor';

export type RunLocalOutcome =
  | { kind: 'answered'; params: RunCodeParams; checkpoint: ErrorCheckpoint | null; response: RunResponse; ms: number }
  | { kind: 'discarded'; params: RunCodeParams; ms: number }
  | { kind: 'failed'; error: unknown; ms: number };

/**
 * One run: the editor checkpoint's text (the screen's when the editor is silent), the runner, and the stale rule (an answer for code that
 * has since moved is discarded). Cards and toasts stay with the caller.
 */
export type RunLocal = Message<'RunLocal', Promise<RunLocalOutcome>> & {
  editor: Pick<RunEditor, 'checkpoint'> | null | undefined;
  given: RunCodeParams;
  /**
   * Whether the code and language the run was made on still stand. `editorText` is what the editor holds after the run, when it
   * answers: the screen's copy can trail it by seconds, and a right answer was thrown away for a key the screen had not heard of.
   */
  isCurrent: (params: RunCodeParams, editorText: string | undefined) => boolean;
  problemId: string | undefined;
  mode: string;
};
export const runLocalHandler: Handler<RunLocal, Pick<LeetCodePorts, 'runner' | 'clock'>> = async (
  { editor, given, isCurrent, problemId, mode },
  { runner, clock }
) => {
  const startedAt = clock();
  try {
    const checkpoint = (await editor?.checkpoint()) ?? null;
    const params = checkpoint ? { ...given, code: checkpoint.text } : given;
    const response = await runner.run(params);
    const ms = clock() - startedAt;
    const held = checkpoint ? await editor?.checkpoint() : null;
    if (!isCurrent(params, held?.text)) {
      Logger.info('editor_v2.run_local.discarded', { problemId, mode, lang: params.lang, ms });
      return { kind: 'discarded', params, ms };
    }
    return { kind: 'answered', params, checkpoint, response, ms };
  } catch (error) {
    const ms = clock() - startedAt;
    Logger.withError(error).withMetadata({ problemId, mode, lang: given.lang, ms }).error('editor_v2.run_local.error');
    return { kind: 'failed', error, ms };
  }
};

/** Starts what the runner needs before its first run in `lang`. */
export type WarmUpRunner = Message<'WarmUpRunner', void> & { lang: string };
export const warmUpRunnerHandler: Handler<WarmUpRunner, Pick<LeetCodePorts, 'runner'>> = ({ lang }, { runner }) => runner.warmUp?.(lang);

export type FormatCode = Message<'FormatCode', Promise<string>> & { lang: string; code: string };
export const formatCodeHandler: Handler<FormatCode, Pick<LeetCodePorts, 'gateway'>> = ({ lang, code }, { gateway }) => gateway.format({ lang, code });
