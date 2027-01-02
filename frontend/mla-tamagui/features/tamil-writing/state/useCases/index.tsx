import type { UseCases } from '@lib/use-case';
import { createContext, useContext, type ReactNode } from 'react';

import { checkAnswerHandler, loadCourseHandler, openTaskHandler, saveCourseProgressHandler } from './course';
import { loadFlashCardsHandler, rateFlashCardHandler, turnFlashCardsHandler } from './flashCards';
import { loadTamilFontHandler } from './font';
import { playRecordingHandler, stopRecordingHandler } from './recording';

export const tamilWritingHandlers = {
  LoadCourse: loadCourseHandler,
  OpenTask: openTaskHandler,
  SaveCourseProgress: saveCourseProgressHandler,
  CheckAnswer: checkAnswerHandler,
  LoadFlashCards: loadFlashCardsHandler,
  TurnFlashCards: turnFlashCardsHandler,
  RateFlashCard: rateFlashCardHandler,
  PlayRecording: playRecordingHandler,
  StopRecording: stopRecordingHandler,
  LoadTamilFont: loadTamilFontHandler,
};
export type TamilWritingUseCases = UseCases<typeof tamilWritingHandlers>;

const TamilWritingContext = createContext<TamilWritingUseCases | null>(null);

export function TamilWritingProvider({ value, children }: { value: TamilWritingUseCases; children: ReactNode }) {
  return <TamilWritingContext.Provider value={value}>{children}</TamilWritingContext.Provider>;
}

/** Runs a use case of Tamil writing. */
export function useTamilWriting(): TamilWritingUseCases {
  const run = useContext(TamilWritingContext);
  if (!run) throw new Error('TamilWritingProvider missing');
  return run;
}
