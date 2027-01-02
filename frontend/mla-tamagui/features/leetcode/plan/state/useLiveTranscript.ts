import { Logger } from '@lib/logging';
import { useCallback, useRef, useState } from 'react';
import { Platform } from 'react-native';

import { errorStatus } from '../../domain/voiceEditIdentity';
import { useLeetCode } from '../../state/useCases';
import { useVoiceRecording } from '../../state/useVoiceRecording';

const DEFAULT_CHUNK_MS = 1500;

export interface LiveTranscriptOptions {
  /** Shared by every clip of this session; one turn's edit id. */
  editId: string;
  /** How long each recording runs before it is cut and posted. */
  chunkMs?: number;
}

export interface LiveTranscriptResult {
  listening: boolean;
  /** Chunk transcripts joined by single spaces, strictly in chunk order. */
  text: string;
  start: () => Promise<void>;
  stop: () => Promise<string>;
  cancel: () => void;
  /** Wall time (ms) of each chunk's HTTP call, in chunk order. */
  chunkMs: number[];
}

/**
 * Records the mic in fixed-length chunks while the user talks: every
 * `chunkMs` the recorder is stopped, the clip is posted for transcription,
 * and recording restarts immediately. Transcripts are appended in chunk
 * order even when the backend answers out of order.
 */
export function useLiveTranscript({
  editId,
  chunkMs = DEFAULT_CHUNK_MS,
}: LiveTranscriptOptions): LiveTranscriptResult {
  const { startRecording, stopRecording } = useVoiceRecording();
  const [listening, setListening] = useState(false);
  const [text, setText] = useState('');
  const { run } = useLeetCode();
  const [wallTimes, setWallTimes] = useState<number[]>([]);

  const listeningRef = useRef(false);
  const intervalRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const operation = useRef<Promise<void> | null>(null);
  const finishing = useRef(false);
  const canceled = useRef(false);
  const nextIndexRef = useRef(0);
  const nextToAppendRef = useRef(0);
  const bufferRef = useRef(
    new Map<number, { transcript: string; wallMs: number } | null>()
  );
  const pendingRef = useRef<Promise<void>[]>([]);
  const textRef = useRef('');

  const clearTimer = useCallback(() => {
    if (intervalRef.current !== null) {
      clearInterval(intervalRef.current);
      intervalRef.current = null;
    }
  }, []);

  const appendTranscript = useCallback(
    (index: number, entry: { transcript: string; wallMs: number } | null) => {
      if (canceled.current) return;
      bufferRef.current.set(index, entry);
      while (bufferRef.current.has(nextToAppendRef.current)) {
        const entry = bufferRef.current.get(nextToAppendRef.current);
        bufferRef.current.delete(nextToAppendRef.current);
        nextToAppendRef.current += 1;
        if (!entry) continue;
        textRef.current =
          textRef.current.length > 0
            ? `${textRef.current} ${entry.transcript}`
            : entry.transcript;
        setText(textRef.current);
        setWallTimes((prev) => [...prev, entry.wallMs]);
      }
    },
    []
  );

  /**
   * One stats row per clip, so the live-words gate is answerable from
   * EDIT_EVENTS rather than from logs: every row shares the turn's `editId`
   * and is told apart by its chunk index.
   */
  const recordChunkStat = useCallback(
    (
      index: number,
      wallMs: number | null,
      transcriptChars: number | null,
      error: string | null
    ) => {
      void run({
        kind: 'ReportEdit',
        row: {
          editId,
          source: 'plan-voice',
          route: 'transcribe-chunk',
          chunkIndex: index,
          problemId: null,
          platform: Platform.OS,
          transcribeWallMs: wallMs,
          planWallMs: null,
          postConfirmWaitMs: null,
          speculativeHit: false,
          localFastPath: false,
          outcome: error === null ? 'auto' : 'error',
          pickedIndex: null,
          alternatives: 0,
          transcriptChars,
          codeCharsBefore: 0,
          codeCharsAfter: null,
          error: error === null ? null : error.slice(0, 300),
        },
      });
    },
    [editId, run]
  );

  const cutChunk = useCallback(async (): Promise<void> => {
    const index = nextIndexRef.current;
    nextIndexRef.current += 1;
    try {
      const clip = await stopRecording();
      if (canceled.current) return;
      const restart = listeningRef.current
        ? startRecording().catch((err) => {
            Logger.withError(err)
              .withMetadata({ chunkIndex: index, editId })
              .error('live_transcript.chunk.error');
          })
        : undefined;
      if (!clip) {
        Logger.warn('live_transcript.chunk.empty', { chunkIndex: index, editId });
        appendTranscript(index, null);
        await restart;
        return;
      }

      const ext = clip.mimeType.split('/')[1] ?? 'webm';
      Logger.withMetadata({ chunkIndex: index, editId }).info(
        'live_transcript.chunk.sent'
      );
      const pending = run({
        kind: 'TranscribeClip',
        clip: { audioUri: clip.uri, mimeType: clip.mimeType, filename: `${editId}-${index}.${ext}`, editId, chunkIndex: index },
      })
        .then((res) => {
          Logger.withMetadata({
            chunkIndex: index,
            wallMs: res.wallMs,
            transcriptLength: res.transcript.length,
            editId,
          }).info('live_transcript.chunk.received');
          appendTranscript(index, { transcript: res.transcript, wallMs: res.wallMs });
          void recordChunkStat(index, res.wallMs, res.transcript.length, null);
        })
        .catch((err) => {
          Logger.withError(err)
            .withMetadata({
              chunkIndex: index,
              editId,
              status: errorStatus(err),
            })
            .error('live_transcript.chunk.error');
          appendTranscript(index, null);
          void recordChunkStat(index, null, null, String(err));
        });
      pendingRef.current.push(pending);
      await restart;
    } catch (err) {
      Logger.withError(err)
        .withMetadata({ chunkIndex: index, editId })
        .error('live_transcript.chunk.error');
      appendTranscript(index, null);
    }
  }, [
    appendTranscript,
    editId,
    recordChunkStat,
    startRecording,
    stopRecording,
    run,
  ]);

  const start = useCallback(async () => {
    if (listeningRef.current || finishing.current) return;
    canceled.current = false;
    listeningRef.current = true;
    setListening(true);
    textRef.current = '';
    setText('');
    setWallTimes([]);
    nextIndexRef.current = 0;
    nextToAppendRef.current = 0;
    bufferRef.current.clear();
    pendingRef.current = [];

    const startup = startRecording();
    operation.current = startup;
    try {
      await startup;
    } catch (err) {
      Logger.withError(err)
        .withMetadata({ editId })
        .error('live_transcript.start_failed');
      listeningRef.current = false;
      if (!canceled.current) setListening(false);
      return;
    } finally {
      if (operation.current === startup) operation.current = null;
    }
    if (!listeningRef.current) return;
    intervalRef.current = setInterval(() => {
      if (operation.current) return;
      const cut = cutChunk();
      operation.current = cut;
      void cut.then(() => {
        if (operation.current === cut) operation.current = null;
      });
    }, chunkMs);
  }, [chunkMs, cutChunk, editId, startRecording]);

  const stop = useCallback(async () => {
    if (!listeningRef.current) return '';
    finishing.current = true;
    listeningRef.current = false;
    clearTimer();
    setListening(false);

    try {
      await operation.current;
      if (canceled.current) await stopRecording();
      else await cutChunk();
      await Promise.all(pendingRef.current);
      return canceled.current ? '' : textRef.current;
    } catch (err) {
      Logger.withError(err).withMetadata({ editId }).error('live_transcript.stop_failed');
      return '';
    } finally {
      pendingRef.current = [];
      finishing.current = false;
    }
  }, [clearTimer, cutChunk, editId, stopRecording]);

  const cancel = useCallback(() => {
    const wasListening = listeningRef.current;
    canceled.current = true;
    listeningRef.current = false;
    clearTimer();
    if (!wasListening) return;
    void (async () => {
      try {
        await operation.current;
        await stopRecording();
      } catch (err) {
        Logger.withError(err).withMetadata({ editId }).error('live_transcript.cancel_failed');
      }
    })();
  }, [clearTimer, editId, stopRecording]);

  return { listening, text, start, stop, cancel, chunkMs: wallTimes };
}
