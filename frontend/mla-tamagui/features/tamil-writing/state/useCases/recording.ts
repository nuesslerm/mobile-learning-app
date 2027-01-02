import type { Handler, Message } from '@lib/use-case';

import type { TamilAudioPort } from '../../domain/lessons/ports';

/** Plays an exercise's recording; `onStarted` is told once it can be heard. */
export type PlayRecording = Message<'PlayRecording', Promise<void>> & { exerciseId: string; slow: boolean; onStarted: () => void };
export const playRecordingHandler: Handler<PlayRecording, { audio: TamilAudioPort }> = ({ exerciseId, slow, onStarted }, { audio }) => audio.play(exerciseId, slow, onStarted);

export type StopRecording = Message<'StopRecording', void>;
export const stopRecordingHandler: Handler<StopRecording, { audio: TamilAudioPort }> = (_, { audio }) => audio.stop();
