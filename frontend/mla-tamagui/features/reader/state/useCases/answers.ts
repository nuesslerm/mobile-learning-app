import type { Handler, Message } from '@lib/use-case';

import type { Evidence, Turn } from '../../domain/journal';
import type { Connection, ReaderPorts } from '../../domain/ports';

type Asked = { pair: Connection; prior?: Turn; signal: AbortSignal };

/** Finds out what the captured sources ask for. */
export type InferTask = Message<'InferTask', ReturnType<ReaderPorts['infer']>> & Asked & { sources: Evidence[] };
export const inferTaskHandler: Handler<InferTask, Pick<ReaderPorts, 'infer'>> = ({ pair, prior, sources, signal }, { infer }) => infer(pair, prior, sources, signal);

/** Writes one answer; `level` counts the improvements on the plain one. */
export type GenerateAnswer = Message<'GenerateAnswer', ReturnType<ReaderPorts['generate']>> & Asked & { question: string; level: number; strategy?: string };
export const generateAnswerHandler: Handler<GenerateAnswer, Pick<ReaderPorts, 'generate'>> = ({ pair, prior, question, level, signal, strategy }, { generate }) =>
  generate(pair, prior, question, level, signal, strategy);
