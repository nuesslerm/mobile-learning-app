import type { DeviceInputs } from '@lib/app-platform';
import type { ProblemFeed, Snapshot } from './problems';
import type { Journal, Evidence, Turn } from './journal';
import type { PreferencesPort } from './preferences';
import type { ReaderSource, ReaderAnswer } from './answer';
import type { interpret, parseAnswer } from './response';

export type PairMethod = 'password' | 'code';
export type Connection = { url: string; token: string; scope: string };
export type Delivery = 'saving' | 'transcribing' | 'sending' | 'retry' | 'offline';
export type Deployment = {
  version: string;
  model?: string;
  effort?: string;
  provider?: string;
  deadlineSeconds?: number;
  fallback?: string | null;
  answerMode?: string;
};
export type OpenProblems = (
  pair: Connection,
  // The local reading position can differ from the server selection. Return the visible revision.
  receive: (state: Snapshot, deltaId?: string) => string | undefined,
  warning: (message: string) => void,
  progress?: (stage?: Delivery) => void,
  offline?: () => void,
  deployment?: (data: Deployment | undefined) => void
) => ProblemFeed;

export type Demo = {
  title: string;
  evidence: string;
  source: ReaderSource;
  prompts: readonly [string, string];
  followup: (
    turn: Turn,
    second: boolean
  ) => ReaderAnswer & { question: string; focusSteps: readonly string[] };
};
export function isTailnet(url?: string) {
  return !!url && /^https:\/\/[a-z0-9.-]+\.ts\.net(:[0-9]+)?\/?$/i.test(url);
}
export type ReaderPorts = {
  defaultServer?: string;
  demos: readonly [Demo, ...Demo[]];
  chat?: (thread?: string) => void;
  openProblems?: OpenProblems;
  restore: (server?: string) => Promise<Connection | undefined>;
  connect: (host: string, credential: string, method: PairMethod | 'tailscale') => Promise<Connection>;
  infer: (
    pair: Connection,
    prior: Turn | undefined,
    sources: Evidence[],
    signal: AbortSignal
  ) => Promise<ReturnType<typeof interpret>>;
  generate: (
    pair: Connection,
    prior: Turn | undefined,
    question: string,
    level: number,
    signal: AbortSignal,
    strategy?: string
  ) => Promise<ReturnType<typeof parseAnswer>>;
  saved: (pair: Connection) => Promise<Journal | undefined>;
  save: (pair: Connection, book: Journal) => void;
  preferences: PreferencesPort;
  copyText: (text: string) => Promise<boolean>;
  clipboard: (kind: 'address' | 'text', pasted?: string) => Promise<string>;
  photos: (scope: string, source?: 'camera' | 'photos') => Promise<Evidence[]>;
  pasteSource: (scope: string) => Promise<Evidence[]>;
  record: DeviceInputs['record'];
  pasteButton?: boolean;
};
