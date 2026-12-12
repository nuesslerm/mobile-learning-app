// Waiting for an event, never for a guessed duration (issue 128). Every wait names what it waits for and the deadline
// by which it must have happened; the polling an event without a notification needs stays in here, the only place
// `wf check --waits` lets a timer stand in for an event.

import { spawn } from 'node:child_process';

const FIRST_POLL_MS = 1;
const LONGEST_POLL_MS = 50;

/** An event that did not happen by its deadline. */
export class Missed extends Error {
  readonly what: string;
  readonly deadlineMs: number;

  constructor(what: string, deadlineMs: number) {
    super(`${what} did not happen within ${deadlineMs} ms`);
    this.name = 'Missed';
    this.what = what;
    this.deadlineMs = deadlineMs;
  }
}

/** The last error of an operation that failed on every attempt. */
export class Exhausted extends Error {
  readonly what: string;
  readonly attempts: number;
  readonly last: unknown;

  constructor(what: string, attempts: number, last: unknown) {
    super(`${what} failed ${attempts} times, last: ${last instanceof Error ? last.message : String(last)}`);
    this.name = 'Exhausted';
    this.what = what;
    this.attempts = attempts;
    this.last = last;
  }
}

/** How a retried operation spaces its attempts: the pause doubles from `firstMs` up to `longestMs`, for at most `attempts`. */
export type Backoff = { firstMs: number; longestMs: number; attempts: number };

const unitMs = (unit: string): number => (unit === 'ms' ? 1 : unit === 'm' ? 60_000 : unit === 'h' ? 3_600_000 : 1000);

/** `500ms`, `30s`, `2m`, `1h` or a bare number of seconds, as milliseconds; anything else is `undefined`. */
export function parseDuration(text: string): number | undefined {
  const match = /^(\d+)(ms|s|m|h)?$/.exec(text);
  return match ? Number(match[1]) * unitMs(match[2] ?? 's') : undefined;
}

const pause = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/** Resolves with what `probe` reports (anything but `undefined`) once it happens, or rejects with `Missed` at the deadline. */
export async function waitUntil<T>(what: string, { deadlineMs }: { deadlineMs: number }, probe: () => T | undefined | Promise<T | undefined>): Promise<T> {
  const start = Date.now();
  let poll = FIRST_POLL_MS;
  for (;;) {
    const found = await probe();
    if (found !== undefined) return found;
    const left = deadlineMs - (Date.now() - start);
    if (left <= 0) throw new Missed(what, deadlineMs);
    await pause(Math.min(poll, left));
    poll = Math.min(poll * 2, LONGEST_POLL_MS);
  }
}

/** Resolves with `promise` when it settles within `deadlineMs`, or rejects with `Missed` at the deadline; the deadline's timer never outlives the promise. */
export function withinDeadline<T>(what: string, deadlineMs: number, promise: Promise<T>): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Missed(what, deadlineMs)), deadlineMs);
    promise.then(
      (value) => {
        clearTimeout(timer);
        resolve(value);
      },
      (error: unknown) => {
        clearTimeout(timer);
        reject(error);
      },
    );
  });
}

/**
 * Lets `ms` pass on purpose because the duration is the behaviour itself: a synthetic touch held, gesture frames spaced,
 * a frame-rate cap, a simulated latency. Never a stand-in for an event: what is waited for uses `waitUntil`.
 */
export function pace(_what: string, ms: number): Promise<void> {
  return pause(ms);
}

/** Runs `attempt` until it resolves or the policy's attempts are spent. */
export async function retry<T>(what: string, policy: Backoff, attempt: () => Promise<T>): Promise<T> {
  let wait = policy.firstMs;
  for (let tried = 1; ; tried++) {
    try {
      return await attempt();
    } catch (last) {
      if (tried >= Math.max(1, policy.attempts)) throw new Exhausted(what, tried, last);
      await pause(wait);
      wait = Math.min(wait * 2, policy.longestMs);
    }
  }
}

/** What a child program did: its exit code (`null` when a signal ended it) and what it wrote. */
export type Ran = { code: number | null; stdout: string; stderr: string };

function runChild(argv: string[], deadlineMs: number, stdio: 'capture' | 'inherit', input?: string): Promise<Ran> {
  return new Promise<Ran>((resolve, reject) => {
    const [program = '', ...args] = argv;
    const child = spawn(program, args, { stdio: stdio === 'capture' ? [input === undefined ? 'ignore' : 'pipe', 'pipe', 'pipe'] : 'inherit' });
    if (input !== undefined) child.stdin?.end(input);
    const out: Buffer[] = [];
    const err: Buffer[] = [];
    child.stdout?.on('data', (chunk: Buffer) => out.push(chunk));
    child.stderr?.on('data', (chunk: Buffer) => err.push(chunk));
    const timer = setTimeout(() => {
      child.kill('SIGKILL');
      reject(new Missed('the child to exit', deadlineMs));
    }, deadlineMs);
    child.on('error', (error) => {
      clearTimeout(timer);
      reject(error);
    });
    child.on('close', (code) => {
      clearTimeout(timer);
      resolve({ code, stdout: Buffer.concat(out).toString('utf8'), stderr: Buffer.concat(err).toString('utf8') });
    });
  });
}

/** Runs `argv` with stdin closed (or fed `input`) and both output streams read as it runs; kills it and rejects with `Missed` at the deadline. */
export function output(argv: string[], { deadlineMs, input }: { deadlineMs: number; input?: string }): Promise<Ran> {
  return runChild(argv, deadlineMs, 'capture', input);
}

/** Runs `argv` with the caller's stdio and resolves with its exit code; kills it and rejects with `Missed` at the deadline. */
export async function status(argv: string[], { deadlineMs }: { deadlineMs: number }): Promise<number | null> {
  return (await runChild(argv, deadlineMs, 'inherit')).code;
}
