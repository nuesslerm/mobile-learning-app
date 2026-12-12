import { spawn } from 'node:child_process';

import { Missed } from '../index';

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
