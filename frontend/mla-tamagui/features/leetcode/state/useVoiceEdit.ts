// Off by default, the code stays wired: see domain/featureFlags.ts.
import { useOnUnmount } from '@lib/effects';
import { Logger } from '@lib/logging';
import { parseLocalEdit } from '../domain/voice/localEdits';
import { editSizeLimitsFor, validateAlternative } from '../domain/voice/validator';
import { type ClientEditStat, type EditSource } from '../domain/voice/editStats';
import { type EditAlternative, type VoiceEditResponse } from '../domain/voice/commands';
import { useCallback, useRef, useState } from 'react';
import { Platform } from 'react-native';

import type { EditBasis } from '../domain/editor/voiceEditPlan';
import type { Timed } from '../domain/ports';
import { useLeetCodePorts } from './ports';
import {
  compactVoiceError,
  errorStatus,
  newEditId,
} from '../domain/voiceEditIdentity';

import { selectAutoApplyAlternative } from './selectAutoApplyAlternative';
import { useVoiceRecording, type VoiceRecording } from './useVoiceRecording';

type VoiceEditPhase =
  | 'idle'
  | 'recording'
  | 'transcribing'
  | 'reviewing'
  | 'planning'
  | 'choosing'
  | 'applied'
  | 'error';

interface VoiceEditState {
  phase: VoiceEditPhase;
  /** How this turn's instruction is produced: spoken and transcribed, or typed. Null while idle. */
  source: EditSource | null;
  /** One id per turn, shared with the server's rows for the same turn. Null while idle. */
  editId: string | null;
  /** The just-recorded clip's local URI, kept through transcribing/reviewing so it can be played back. */
  recordingUri: string | null;
  /** Whisper's transcript, then the user's own edits on top of it while phase is 'reviewing'. */
  transcript: string | null;
  alternatives: EditAlternative[];
  error: string | null;
  /** The alternative that should be auto-applied when the phase becomes 'applied'. */
  autoApply: EditAlternative | null;
  /** The editor the plan was made for (text, revision, instance): the apply and the picker use it. Null without a basis reader. */
  basis: EditBasis | null;
}

export type AutoApplyPlan = { alternative: EditAlternative; basis: EditBasis | null };

export interface UseVoiceEditResult {
  state: VoiceEditState;
  /** Current recording duration, updated while phase is 'recording'. */
  durationMs: number;
  /** Real mic-level samples (0-1) while phase is 'recording' -- see useVoiceRecording. */
  amplitudes: number[];
  start: () => Promise<void>;
  /**
   * Opens the review sheet for a typed instruction: no recording, no
   * transcription, straight to 'reviewing' with an empty (or given) text.
   * Send then takes exactly the path a spoken transcript takes.
   */
  startTextEdit: (initialText?: string) => void;
  /** Stops recording and moves to 'transcribing' -> 'reviewing'. Does NOT engage the LLM. */
  stop: () => Promise<void>;
  /** Edits the transcript shown in the review sheet, before it's sent for planning. */
  updateTranscript: (text: string) => void;
  /** Sends the (possibly edited) transcript for LLM planning. Only valid while phase is 'reviewing'. */
  confirmSend: () => Promise<AutoApplyPlan | undefined>;
  /** Discards the current recording/transcript and returns to 'idle' so the user can record again. */
  reRecord: () => void;
  cancel: () => void;
  dismiss: () => void;
  /**
   * The screen applied an alternative -- from the picker (`pickedIndex`) or
   * the auto-apply -- producing `codeAfter`. Recorded on the turn's stats row;
   * call it before `dismiss`.
   */
  markApplied: (applied: { pickedIndex?: number; codeAfter: string }) => void;
  /**
   * The screen could not apply the edit (the editor refused it): ends the turn in the
   * error phase with `message`, which the banner shows and the stats row records.
   */
  fail: (message: string) => void;
}

/**
 * `filename` is caller-supplied with a fixed extension (e.g. `two-sum.m4a`),
 * but the real container varies by platform (web records webm, not m4a) --
 * matching the extension to the recording's own mimeType keeps the upload's
 * metadata honest even though ffmpeg itself sniffs content, not the name.
 */
function filenameForMimeType(filename: string, mimeType: string): string {
  const ext = mimeType.split('/')[1];
  if (!ext) return filename;
  return `${filename.replace(/\.[^./]+$/, '')}.${ext}`;
}

const EMPTY_STATE: VoiceEditState = {
  phase: 'idle',
  source: null,
  editId: null,
  recordingUri: null,
  transcript: null,
  alternatives: [],
  error: null,
  autoApply: null,
  basis: null,
};

export const EDITOR_NOT_READY = 'The editor is not ready. Try again.';

/**
 * The transport adapter normalizes network failures into a
 * `VoiceEditTransportError` carrying a `status`; anything else the port
 * rejects with is a plain error or an unexpected value.
 */
const ERROR_SHOWN_MS = 8_000;

function errorMessage(err: unknown): string {
  const status = (err as { status?: unknown } | null)?.status;
  if (err instanceof Error && typeof status === 'number') {
    return `Server error (${status}): ${err.message}`;
  }
  return err instanceof Error ? err.message : String(err);
}

/**
 * The client half of one turn's stats row, accumulated as the turn runs and
 * sent once when it ends (applied, picked, dismissed, cancelled, error). Kept
 * in a ref, not state: it never renders anything.
 */
type TurnStats = Omit<ClientEditStat, 'outcome' | 'error'> & {
  /** True once a row was sent for this turn -- a turn ends exactly once. */
  sent: boolean;
};

type SpeculativePlan = {
  transcript: string;
  code: string;
  basis: EditBasis | null;
  language: string;
  promise: Promise<Timed<VoiceEditResponse>>;
};

function plannedFrom(plan: SpeculativePlan, basis: EditBasis | null, currentCode: string): boolean {
  if (basis && plan.basis)
    return plan.basis.revision === basis.revision && plan.basis.instance === basis.instance;
  return !basis && !plan.basis && plan.code === currentCode;
}

/**
 * The backend validates each alternative against the code it was sent,
 * with whatever version of the DSL rules that deployment carries. The
 * client holds the actual buffer and the current rules, so its verdict
 * is the one that decides what can be applied -- otherwise an
 * alternative this app could apply perfectly well stays greyed out
 * until the backend ships, which is the difference between a voice
 * session that can continue and one that is stuck.
 */
function revalidate(
  planned: EditAlternative[],
  code: string,
  transcript: string,
  editId: string | undefined
): EditAlternative[] {
  const alternatives = planned.map((alt) => validateAlternative(alt, code, editSizeLimitsFor(transcript)));
  const rescued = alternatives.filter((alt, i) => alt.valid && planned[i]?.valid === false).length;
  if (rescued > 0) Logger.info('voice_edit.plan.revalidated', { rescued });
  if (alternatives.every((alt) => alt.valid === false)) {
    const reason = alternatives.find((alt) => alt.invalidReason)?.invalidReason;
    Logger.warn('voice_edit.plan.none_valid', {
      editId,
      alternatives: alternatives.length,
      invalidReason: reason ? compactVoiceError(reason) : undefined,
    });
  }
  return alternatives;
}

export function useVoiceEdit(
  currentCode: string,
  language: string,
  filename: string,
  context: {
    problemId?: string | null;
    /**
     * Reads what the editor holds now (null: it cannot be read). With it a plan is made for the editor's own text and
     * revision, not for `currentCode`, which lags a keystroke; without it the hook plans against `currentCode`.
     */
    readBasis?: () => Promise<EditBasis | null>;
  } = {}
): UseVoiceEditResult {
  const { voice } = useLeetCodePorts();
  const recording = useVoiceRecording();
  const [state, setState] = useState<VoiceEditState>(EMPTY_STATE);
  const errorTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  // An error is shown for a while and then leaves by itself; a newer error restarts the wait.
  const showError = useCallback((message: string) => {
    setState({ ...EMPTY_STATE, phase: 'error', error: message });
    clearTimeout(errorTimer.current);
    errorTimer.current = setTimeout(() => {
      Logger.info('voice_edit.error_expired', {});
      setState((current) => (current.phase === 'error' ? EMPTY_STATE : current));
    }, ERROR_SHOWN_MS);
  }, []);
  useOnUnmount(() => clearTimeout(errorTimer.current));
  const turnStatsRef = useRef<TurnStats | null>(null);
  const problemId = context.problemId ?? null;
  const readBasis = context.readBasis;

  const beginTurn = useCallback(
    (source: EditSource): string => {
      const editId = newEditId();
      turnStatsRef.current = {
        editId,
        source,
        problemId,
        platform: Platform.OS,
        transcribeWallMs: null,
        planWallMs: null,
        postConfirmWaitMs: null,
        speculativeHit: false,
        localFastPath: false,
        pickedIndex: null,
        alternatives: 0,
        transcriptChars: null,
        codeCharsBefore: currentCode.length,
        codeCharsAfter: null,
        sent: false,
      };
      return editId;
    },
    [currentCode.length, problemId]
  );

  const endTurn = useCallback(
    (outcome: ClientEditStat['outcome'], error: string | null = null) => {
      const turn = turnStatsRef.current;
      if (!turn || turn.sent) return;
      turn.sent = true;
      const { sent: _sent, ...fields } = turn;
      void voice.sendEditStats({ ...fields, outcome, error });
    },
    [voice]
  );
  /**
   * A plan already in flight for a transcript the user has not confirmed yet.
   *
   * The review step is dead time for the backend: whisper has answered, the
   * user is reading, and nothing is being computed. Planning is also the
   * slowest call in the flow by a wide margin -- measured against the deployed
   * planner, transcription is a steady 12-13s while the same planning request
   * took 20.5s, 37.5s and 75.7s on three identical runs. Starting it the
   * moment the transcript arrives moves that whole call off the critical path
   * whenever the user accepts what whisper heard, which is the common case.
   *
   * Keyed by the exact transcript and code it was computed for (with a basis
   * reader: the editor's revision and instance), so an edited transcript falls
   * back to a fresh request rather than quietly planning against words the
   * user rejected.
   */
  const speculativePlanRef = useRef<SpeculativePlan | null>(null);

  const start = useCallback(async () => {
    speculativePlanRef.current = null;
    const editId = beginTurn('voice');
    Logger.info('voice_edit.start', { codeLength: currentCode.length, editId });
    setState({ ...EMPTY_STATE, phase: 'recording', source: 'voice', editId });
    try {
      await recording.startRecording();
    } catch (error) {
      Logger.withError(error).warn('voice_edit.recording_failed');
      const message = errorMessage(error);
      endTurn('error', message);
      showError(message);
    }
  }, [currentCode.length, recording, beginTurn, endTurn, showError]);

  const startTextEdit = useCallback(
    (initialText = '') => {
      speculativePlanRef.current = null;
      const editId = beginTurn('text');
      Logger.info('voice_edit.text_start', {
        codeLength: currentCode.length,
        editId,
      });
      setState({
        ...EMPTY_STATE,
        phase: 'reviewing',
        source: 'text',
        editId,
        transcript: initialText,
      });
    },
    [currentCode.length, beginTurn]
  );

  const runTranscribe = useCallback(
    async (voiceRecording: VoiceRecording | null) => {
      const editId = turnStatsRef.current?.editId;
      if (!voiceRecording) {
        Logger.warn('voice_edit.empty_recording', { editId });
        setState({
          ...EMPTY_STATE,
          phase: 'error',
          error: 'Recording was empty.',
        });
        return;
      }

      setState((prev) => ({
        ...prev,
        phase: 'transcribing',
        recordingUri: voiceRecording.uri,
      }));
      const startedAt = Date.now();
      Logger.info('voice_edit.transcribe.send', {
        durationMs: voiceRecording.durationMs,
        editId,
      });

      try {
        const { transcript, wallMs } = await voice.transcribe({
          audioUri: voiceRecording.uri,
          mimeType: voiceRecording.mimeType,
          filename: filenameForMimeType(filename, voiceRecording.mimeType),
          editId,
        });
        if (turnStatsRef.current) {
          turnStatsRef.current.transcribeWallMs = wallMs;
          turnStatsRef.current.transcriptChars = transcript.length;
        }
        Logger.info('voice_edit.transcribe.response', {
          transcriptLength: transcript.length,
          ms: Date.now() - startedAt,
          wallMs,
          editId,
        });
        // Fire the plan now, against whisper's own words. `.catch` here only
        // stops an unhandled rejection while nobody is awaiting it; the real
        // error handling still happens in confirmSend, which re-throws it.
        // With a reader the plan is for the editor's own text; an editor that
        // cannot be read starts none (Send reads it again).
        const basis = readBasis ? await readBasis() : null;
        if (!readBasis || basis) {
          const code = basis?.text ?? currentCode;
          const speculative = voice.plan({
            transcript,
            currentCode: code,
            language,
            source: 'voice',
            editId,
          });
          speculative.catch(() => undefined);
          speculativePlanRef.current = {
            transcript,
            code,
            basis,
            language,
            promise: speculative,
          };
          Logger.info('voice_edit.plan.speculative_start', {
            transcriptLength: transcript.length,
          });
        }
        setState((prev) => ({
          ...prev,
          phase: 'reviewing',
          transcript,
        }));
      } catch (err) {
        const message = errorMessage(err);
        Logger.withError(err)
          .withMetadata({
            ms: Date.now() - startedAt,
            status: errorStatus(err),
            editId,
          })
          .error('voice_edit.transcribe.error');
        endTurn('error', message);
        showError(message);
      }
    },
    [filename, currentCode, language, endTurn, voice, readBasis]
  );

  const stop = useCallback(async () => {
    if (!recording.isRecording) return;
    Logger.info('voice_edit.stop', { durationMs: recording.durationMs });
    try {
      await runTranscribe(await recording.stopRecording());
    } catch (error) {
      Logger.withError(error).warn('voice_edit.stop_failed');
      const message = errorMessage(error);
      endTurn('error', message);
      showError(message);
    }
  }, [recording, runTranscribe, endTurn, showError]);

  const updateTranscript = useCallback((text: string) => {
    setState((prev) =>
      prev.phase === 'reviewing' ? { ...prev, transcript: text } : prev
    );
  }, []);

  const confirmSend = useCallback(async (): Promise<AutoApplyPlan | undefined> => {
    const transcript = state.transcript;
    if (state.phase !== 'reviewing' || !transcript) return;

    // With a reader, everything below works on the editor's own text and
    // revision. Planning is shown first so a second tap while it is read
    // is ignored.
    let basis: EditBasis | null = null;
    if (readBasis) {
      setState((prev) => ({ ...prev, phase: 'planning' }));
      basis = await readBasis();
      if (!basis) {
        Logger.info('voice_edit.basis.unavailable', {
          editId: turnStatsRef.current?.editId,
        });
        speculativePlanRef.current = null;
        endTurn('error', EDITOR_NOT_READY);
        showError(EDITOR_NOT_READY);
        return;
      }
    }
    const code = basis?.text ?? currentCode;

    // A rename needs no planner: the transcript names both symbols and the
    // buffer says where the old one is. Skipping the round trip is the
    // difference between an edit that lands now and one that lands in ten
    // seconds -- and this is the edit a speaker repeats most.
    const local = parseLocalEdit(transcript, code, language);
    if (local) {
      Logger.info('voice_edit.plan.local', {
        commandTypes: local.commands.map((c) => c.type),
        editId: turnStatsRef.current?.editId,
      });
      speculativePlanRef.current = null;
      if (turnStatsRef.current) {
        turnStatsRef.current.localFastPath = true;
        turnStatsRef.current.transcriptChars = transcript.length;
        turnStatsRef.current.alternatives = 1;
      }
      setState((prev) => ({
        ...prev,
        phase: 'applied',
        transcript,
        alternatives: [local],
        autoApply: local,
        basis,
      }));
      return { alternative: local, basis };
    }

    setState((prev) => ({ ...prev, phase: 'planning' }));
    const startedAt = Date.now();
    const source = state.source ?? 'voice';
    const editId = turnStatsRef.current?.editId;
    Logger.info('voice_edit.plan.send', {
      codeLength: code.length,
      language,
      transcriptLength: transcript.length,
      // `source` is the logger's own module field; the edit's origin needs another name.
      editSource: source,
      editId,
    });

    try {
      // Reuse the speculative plan only when it was computed for exactly these
      // words and this buffer (the same revision of the same editor, with a
      // reader) -- an edited transcript means the user rejected what it was
      // planning from.
      const pending = speculativePlanRef.current;
      const reusable =
        pending !== null &&
        pending.transcript === transcript &&
        pending.language === language &&
        plannedFrom(pending, basis, currentCode);
      speculativePlanRef.current = null;
      Logger.info('voice_edit.plan.speculative_hit', { reused: reusable });
      const response = await (reusable
        ? pending.promise
        : voice.plan({
            transcript,
            currentCode: code,
            language,
            source,
            editId,
          }));
      const postConfirmWaitMs = Date.now() - startedAt;
      if (turnStatsRef.current) {
        turnStatsRef.current.planWallMs = response.wallMs;
        turnStatsRef.current.postConfirmWaitMs = postConfirmWaitMs;
        turnStatsRef.current.speculativeHit = reusable;
        turnStatsRef.current.transcriptChars = transcript.length;
        turnStatsRef.current.alternatives = response.alternatives.length;
      }
      Logger.info('voice_edit.plan.response', {
        alternatives: response.alternatives.length,
        ms: postConfirmWaitMs,
        wallMs: response.wallMs,
        editSource: source,
        editId,
      });
      const alternatives = revalidate(response.alternatives, code, transcript, editId);
      const autoApply = selectAutoApplyAlternative(alternatives);

      if (autoApply) {
        setState((prev) => ({
          ...prev,
          phase: 'applied',
          transcript: response.transcript,
          alternatives,
          autoApply,
          basis,
        }));
        return { alternative: autoApply, basis };
      } else {
        setState((prev) => ({
          ...prev,
          phase: 'choosing',
          transcript: response.transcript,
          alternatives,
          basis,
        }));
      }
    } catch (err) {
      const message = errorMessage(err);
      Logger.withError(err)
        .withMetadata({
          ms: Date.now() - startedAt,
          status: errorStatus(err),
          editId,
        })
        .error('voice_edit.plan.error');
      endTurn('error', message);
      showError(message);
    }
  }, [
    state.phase,
    state.transcript,
    state.source,
    currentCode,
    language,
    endTurn,
    voice,
    readBasis,
  ]);

  const reRecord = useCallback(() => {
    speculativePlanRef.current = null;
    Logger.info('voice_edit.re_record', {});
    endTurn('cancelled');
    setState(EMPTY_STATE);
  }, [endTurn]);

  const cancel = useCallback(() => {
    speculativePlanRef.current = null;
    Logger.info('voice_edit.cancel', {});
    if (state.phase === 'recording') {
      void recording.cancelRecording().catch((error) => Logger.withError(error).warn('voice_edit.cancel_failed'));
    }
    endTurn('cancelled');
    setState(EMPTY_STATE);
  }, [recording, endTurn, state.phase]);

  const markApplied = useCallback(
    (applied: { pickedIndex?: number; codeAfter: string }) => {
      const turn = turnStatsRef.current;
      if (!turn) return;
      if (applied.pickedIndex !== undefined)
        turn.pickedIndex = applied.pickedIndex;
      turn.codeCharsAfter = applied.codeAfter.length;
    },
    []
  );

  // `dismiss` closes every terminal phase: after an auto-apply, after a pick,
  // when the picker is closed without choosing, when the error banner goes.
  // Which of those it was is what the stats row records.
  const dismiss = useCallback(() => {
    speculativePlanRef.current = null;
    Logger.info('voice_edit.dismiss', {});
    const turn = turnStatsRef.current;
    if (turn && !turn.sent) {
      const outcome: ClientEditStat['outcome'] =
        turn.pickedIndex !== null
          ? 'picked'
          : turn.codeCharsAfter !== null
            ? 'auto'
            : 'dismissed';
      endTurn(outcome);
    }
    setState(EMPTY_STATE);
  }, [endTurn]);

  const fail = useCallback(
    (message: string) => {
      speculativePlanRef.current = null;
      endTurn('error', message);
      showError(message);
    },
    [endTurn]
  );

  return {
    state,
    durationMs: recording.durationMs,
    amplitudes: recording.amplitudes,
    start,
    startTextEdit,
    stop,
    updateTranscript,
    confirmSend,
    reRecord,
    cancel,
    dismiss,
    markApplied,
    fail,
  };
}
