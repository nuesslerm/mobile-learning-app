import type { DeviceFile, DeviceRecording } from '@lib/app-platform';
import type { Handler, Message } from '@lib/use-case';

import type { Evidence } from '../../domain/journal';
import type { ReaderPorts } from '../../domain/ports';

export type CopyText = Message<'CopyText', Promise<boolean>> & { text: string };
export const copyTextHandler: Handler<CopyText, Pick<ReaderPorts, 'copyText'>> = ({ text }, { copyText }) => copyText(text);

export type ReadClipboard = Message<'ReadClipboard', Promise<string>> & { target: 'address' | 'text'; pasted?: string };
export const readClipboardHandler: Handler<ReadClipboard, Pick<ReaderPorts, 'clipboard'>> = ({ target, pasted }, { clipboard }) => clipboard(target, pasted);

/** Takes in pictures or whatever was copied, and keeps the pictures with the scope's journal. */
export type CollectSources = Message<'CollectSources', Promise<Evidence[]>> & { scope: string; from: 'photos' | 'camera' | 'clipboard' };
export const collectSourcesHandler: Handler<CollectSources, Pick<ReaderPorts, 'photos' | 'pasteSource'>> = ({ scope, from }, { photos, pasteSource }) =>
  from === 'clipboard' ? pasteSource(scope) : photos(scope, from);

export type StartRecording = Message<'StartRecording', Promise<DeviceRecording>>;
export const startRecordingHandler: Handler<StartRecording, Pick<ReaderPorts, 'record'>> = (_, { record }) => record();

export type FinishRecording = Message<'FinishRecording', Promise<DeviceFile>> & { recording: DeviceRecording };
export const finishRecordingHandler: Handler<FinishRecording> = ({ recording }) => recording.stop();

export type CancelRecording = Message<'CancelRecording', Promise<void>> & { recording: DeviceRecording };
export const cancelRecordingHandler: Handler<CancelRecording> = ({ recording }) => recording.cancel();
