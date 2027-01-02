import type { UseCases } from '@lib/use-case';
import { createContext, useContext, type ReactNode } from 'react';

import type { ReaderPorts } from '../../domain/ports';
import { generateAnswerHandler, inferTaskHandler } from './answers';
import { pairReaderHandler, restoreReaderHandler, saveJournalHandler } from './connection';
import { cancelRecordingHandler, collectSourcesHandler, copyTextHandler, finishRecordingHandler, readClipboardHandler, startRecordingHandler } from './inputs';
import { loadPreferencesHandler, savePreferencesHandler } from './preferences';
import { followProblemsHandler, retryAnswerHandler, retryDeliveryHandler, selectAnswerHandler, submitCaptureHandler, unfollowProblemsHandler } from './problems';

export const readerHandlers = {
  RestoreReader: restoreReaderHandler,
  PairReader: pairReaderHandler,
  SaveJournal: saveJournalHandler,
  InferTask: inferTaskHandler,
  GenerateAnswer: generateAnswerHandler,
  FollowProblems: followProblemsHandler,
  UnfollowProblems: unfollowProblemsHandler,
  SubmitCapture: submitCaptureHandler,
  SelectAnswer: selectAnswerHandler,
  RetryAnswer: retryAnswerHandler,
  RetryDelivery: retryDeliveryHandler,
  CopyText: copyTextHandler,
  ReadClipboard: readClipboardHandler,
  CollectSources: collectSourcesHandler,
  StartRecording: startRecordingHandler,
  FinishRecording: finishRecordingHandler,
  CancelRecording: cancelRecordingHandler,
  LoadPreferences: loadPreferencesHandler,
  SavePreferences: savePreferencesHandler,
};

/** The reader's use cases, and how this build of it is set up. */
export type Reader = Pick<ReaderPorts, 'demos' | 'chat' | 'pasteButton'> & {
  run: UseCases<typeof readerHandlers>;
  /** Whether RCA answers, and so owns the jobs, instead of this reader. */
  followsProblems: boolean;
  defaultServer?: string;
};

const ReaderContext = createContext<Reader | null>(null);

export function ReaderProvider({ value, children }: { value: Reader; children: ReactNode }) {
  return <ReaderContext.Provider value={value}>{children}</ReaderContext.Provider>;
}

export function useReader(): Reader {
  const reader = useContext(ReaderContext);
  if (!reader) throw new Error('ReaderProvider missing');
  return reader;
}
