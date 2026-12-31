import { Logger } from '@lib/logging';
import React from 'react';

import type { ConsoleState } from '../state/console/useConsole';
import type { useVoiceEdit } from '../state/useVoiceEdit';

type Input = {
  voiceEdit: ReturnType<typeof useVoiceEdit>;
  problemId: string | undefined;
  closeConsole: ConsoleState['closeConsole'];
  send: () => Promise<void>;
};

/** What the person can do with a voice or typed edit, from starting one to sending or dropping it. */
export function useVoiceActions({ voiceEdit, problemId, closeConsole, send }: Input) {
  const start = React.useCallback(async () => {
    Logger.info('editor_v2.voice_start', { problemId });
    closeConsole('voice');
    await voiceEdit.start();
  }, [voiceEdit, problemId, closeConsole]);

  const startText = React.useCallback(() => {
    Logger.info('editor_v2.text_edit_start', { problemId });
    closeConsole('voice');
    voiceEdit.startTextEdit();
  }, [voiceEdit, problemId, closeConsole]);

  const stop = React.useCallback(async () => {
    Logger.info('editor_v2.voice_stop', { problemId });
    await voiceEdit.stop();
  }, [voiceEdit, problemId]);

  const cancel = React.useCallback(() => {
    Logger.info('editor_v2.voice_cancel', { problemId });
    voiceEdit.cancel();
  }, [voiceEdit, problemId]);

  const { dismiss: dismissVoice } = voiceEdit;
  const dismiss = React.useCallback(() => {
    Logger.info('editor_v2.voice_dismiss', { problemId });
    dismissVoice();
  }, [dismissVoice, problemId]);

  const reRecord = React.useCallback(() => {
    Logger.info('editor_v2.voice_re_record', { problemId });
    voiceEdit.reRecord();
    void start();
  }, [voiceEdit, problemId, start]);

  const confirmSend = React.useCallback(async () => {
    Logger.info('editor_v2.voice_confirm_send', { problemId });
    await send();
  }, [send, problemId]);

  return { start, startText, stop, cancel, dismiss, reRecord, confirmSend };
}
export type VoiceActions = ReturnType<typeof useVoiceActions>;
