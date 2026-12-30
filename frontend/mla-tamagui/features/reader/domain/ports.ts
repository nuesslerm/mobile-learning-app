import type { Journal, Evidence, Turn } from './journal';
import type { ReaderSource, ReaderAnswer } from './answer';
import type { interpret, parseAnswer } from './response';

export type Connection = { url: string; token: string; scope: string };
export type ReaderPorts = {
  source: ReaderSource;
  chat?: () => void;
  restore: () => Promise<Connection | undefined>;
  connect: (host: string, code: string) => Promise<Connection>;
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
  photos: (scope: string) => Promise<Evidence[]>;
  followup: (
    turn: Turn,
    single: boolean
  ) => ReaderAnswer & { question: string; focusSteps: readonly string[] };
};
