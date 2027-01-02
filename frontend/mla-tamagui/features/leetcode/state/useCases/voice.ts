import type { Handler, Message } from '@lib/use-case';

import type { LeetCodePorts, VoiceEditTransportPort } from '../../domain/ports';
import type { ClientEditStat } from '../../domain/voice/editStats';

type Voice = Pick<LeetCodePorts, 'voice'>;
type Asked<Method extends 'transcribe' | 'plan'> = Parameters<VoiceEditTransportPort[Method]>[0];
type Answered<Method extends 'transcribe' | 'plan'> = ReturnType<VoiceEditTransportPort[Method]>;

export type TranscribeClip = Message<'TranscribeClip', Answered<'transcribe'>> & { clip: Asked<'transcribe'> };
export const transcribeClipHandler: Handler<TranscribeClip, Voice> = ({ clip }, { voice }) => voice.transcribe(clip);

/** The edits that would do what the instruction says to the code. */
export type PlanEdit = Message<'PlanEdit', Answered<'plan'>> & { instruction: Asked<'plan'> };
export const planEditHandler: Handler<PlanEdit, Voice> = ({ instruction }, { voice }) => voice.plan(instruction);

/** How a turn went, for the statistics. */
export type ReportEdit = Message<'ReportEdit', Promise<void>> & { row: ClientEditStat };
export const reportEditHandler: Handler<ReportEdit, Voice> = ({ row }, { voice }) => voice.sendEditStats(row);
