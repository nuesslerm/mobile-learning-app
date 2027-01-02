import type { UseCases } from '@lib/use-case';
import { createContext, useContext, type ReactNode } from 'react';

import type { LibraryStore } from '../../domain/library/libraryStore';
import type { LeetCodePorts } from '../../domain/ports';
import { loadCaptureStatusHandler, loadLoginStatusHandler } from './account';
import { loadCodeDraftsHandler, saveCodeDraftHandler } from './drafts';
import { loadLibraryHandler, pickListCoverHandler, saveLibraryHandler } from './library';
import { cancelRecordingHandler, followRecordingHandler, startRecordingHandler, stopRecordingHandler } from './recording';
import { formatCodeHandler, runLocalHandler, warmUpRunnerHandler } from './runs';
import { planEditHandler, reportEditHandler, transcribeClipHandler } from './voice';

export const leetCodeHandlers = {
  LoadLibrary: loadLibraryHandler,
  SaveLibrary: saveLibraryHandler,
  PickListCover: pickListCoverHandler,
  LoadLoginStatus: loadLoginStatusHandler,
  LoadCaptureStatus: loadCaptureStatusHandler,
  LoadCodeDrafts: loadCodeDraftsHandler,
  SaveCodeDraft: saveCodeDraftHandler,
  RunLocal: runLocalHandler,
  WarmUpRunner: warmUpRunnerHandler,
  FormatCode: formatCodeHandler,
  StartRecording: startRecordingHandler,
  StopRecording: stopRecordingHandler,
  CancelRecording: cancelRecordingHandler,
  FollowRecording: followRecordingHandler,
  TranscribeClip: transcribeClipHandler,
  PlanEdit: planEditHandler,
  ReportEdit: reportEditHandler,
};

/** LeetCode's use cases, and what its screens read without asking for anything. */
export type LeetCode = Pick<LeetCodePorts, 'libraryContent' | 'clock' | 'timers' | 'editorBridge' | 'flags'> & {
  run: UseCases<typeof leetCodeHandlers>;
  /** The lists a person saved. Every screen shares one, or a list made on one would be missing on the next. */
  library: LibraryStore;
};

const LeetCodeContext = createContext<LeetCode | null>(null);

export function LeetCodeProvider({ value, children }: { value: LeetCode; children: ReactNode }) {
  return <LeetCodeContext.Provider value={value}>{children}</LeetCodeContext.Provider>;
}

/** For what is also shown outside LeetCode, where there is no provider. */
export function useOptionalLeetCode(): LeetCode | null {
  return useContext(LeetCodeContext);
}

export function useLeetCode(): LeetCode {
  const leetCode = useOptionalLeetCode();
  if (!leetCode) throw new Error('LeetCodeProvider missing');
  return leetCode;
}
