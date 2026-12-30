import type { Journal, Evidence, Turn } from './journal';
import type { ReaderSource, ReaderAnswer } from './answer';
import type { interpret, parseAnswer } from './response';

export type Connection = { url: string; token: string; scope: string };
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
export type ReaderPorts = {
  demos: readonly [Demo, ...Demo[]];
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
  clipboard: (kind: 'address' | 'text') => Promise<string>;
  photos: (scope: string) => Promise<Evidence[]>;
};
