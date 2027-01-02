import type { Handler, Message } from '@lib/use-case';

import type { AudioRecordingPort, LeetCodePorts, VoiceRecording } from '../../domain/ports';

type Audio = Pick<LeetCodePorts, 'audio'>;

/** Starts the microphone; false when the person does not allow it. */
export type StartRecording = Message<'StartRecording', Promise<boolean>>;
export const startRecordingHandler: Handler<StartRecording, Audio> = async (_, { audio }) => {
  const granted = await audio.requestPermission();
  if (granted) await audio.start();
  return granted;
};

export type StopRecording = Message<'StopRecording', Promise<VoiceRecording | null>>;
export const stopRecordingHandler: Handler<StopRecording, Audio> = (_, { audio }) => audio.stop();

export type CancelRecording = Message<'CancelRecording', Promise<void>>;
export const cancelRecordingHandler: Handler<CancelRecording, Audio> = async (_, { audio }) => {
  if (audio.cancel) await audio.cancel();
  else await audio.stop();
};

/** Tells `listener` the state and level of the microphone until the returned function is called. */
export type FollowRecording = Message<'FollowRecording', () => void> & { listener: Parameters<AudioRecordingPort['subscribe']>[0] };
export const followRecordingHandler: Handler<FollowRecording, Audio> = ({ listener }, { audio }) => audio.subscribe(listener);
