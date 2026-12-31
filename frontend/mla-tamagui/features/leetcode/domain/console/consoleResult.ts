import { isJavaScriptLanguage, isPythonLanguage } from '../run/runLanguage';
import type { ErrorLocation, RunResponse, TestResult } from '../run/execution';
import { customOutcomeOf } from '../run/customOutcome';
import type { RunPlan } from './runPlan';

export type CaseFocus = { label: string; inputs: Record<string, unknown>; actual: unknown; expected: unknown; stdout: string };
export type LastInput = { label: string; inputs: Record<string, unknown> };
export type ResultCounts = { correct: number; total: number };

type Shared = { mode: RunPlan['mode']; runtimeMs: number; counts: ResultCounts | null; stdout: string };
type Failure = Shared & { message: string; errorAt?: ErrorLocation; fileName: string; lastInput: LastInput | null };

export type ConsoleResult =
  | (Shared & { kind: 'accepted'; focus: CaseFocus | null })
  | (Shared & { kind: 'wrong-answer'; focus: CaseFocus })
  | (Failure & { kind: 'runtime-error' })
  | (Failure & { kind: 'time-limit' })
  | (Failure & { kind: 'compile-error' })
  | (Shared & { kind: 'custom'; inputs: Record<string, unknown>; result: unknown })
  | { kind: 'run-failed'; message: string };

export type ConsoleVerdict = ConsoleResult['kind'];

const TIMEOUT_PREFIXES = ['TimeoutError: Code execution timed out', 'Timeout:'];
const MODULE_LEVEL_TIMEOUT = 'Timeout: module-level';

/** The judge's own words for a run or a case that ran out of time; pinned against the real judge in `consoleVerdicts.test.ts`. */
export const isTimeoutText = (text: string): boolean => TIMEOUT_PREFIXES.some((prefix) => text.startsWith(prefix));

export function fileNameOf(lang: string): string {
  if (isPythonLanguage(lang)) return 'Solution.py';
  if (isJavaScriptLanguage(lang)) return 'Solution.js';
  return 'Solution.cpp';
}

const stdoutOf = (rows: readonly TestResult[]) => rows.map((row) => row.stdout).join('');

type Run = { plan: RunPlan; rows: readonly TestResult[]; shared: Shared };

function lastInputAt({ plan, rows }: Run, index: number): LastInput | null {
  const planned = plan.cases[index];
  return planned ? { label: planned.label, inputs: rows[index]?.input ?? planned.inputs } : null;
}

function failureOf({ plan, shared }: Run, message: string, errorAt: ErrorLocation | undefined, lastInput: LastInput | null): Failure {
  return { ...shared, message, ...(errorAt ? { errorAt } : {}), fileName: fileNameOf(plan.lang), lastInput };
}

function errorResult(run: Run, message: string, errorAt: ErrorLocation | undefined, lastInput: LastInput | null): ConsoleResult {
  if (isTimeoutText(message)) return { kind: 'time-limit', ...failureOf(run, message, undefined, lastInput) };
  return { kind: 'runtime-error', ...failureOf(run, message, errorAt, lastInput) };
}

function customResult(run: Run, response: RunResponse): ConsoleResult {
  const outcome = customOutcomeOf(response, run.plan.cases[0]?.inputs ?? {});
  if (outcome.error !== null) return errorResult(run, outcome.error, outcome.errorAt, lastInputAt(run, 0));
  return { kind: 'custom', ...run.shared, inputs: outcome.inputs, result: outcome.result };
}

function failedCaseResult(run: Run, failed: TestResult, index: number): ConsoleResult {
  const input = lastInputAt(run, index);
  if (failed.error !== null) return errorResult(run, failed.error, failed.error_at, input);
  return { kind: 'wrong-answer', ...run.shared, focus: { label: input?.label ?? `Case ${index + 1}`, inputs: input?.inputs ?? {}, actual: failed.actual, expected: failed.expected, stdout: failed.stdout } };
}

/** The run stopped before it judged every case: only a case that ran out of time is known to be the next one. */
function brokenRunResult(run: Run, response: RunResponse): ConsoleResult {
  const message = response.runtime_error ?? 'Unknown error';
  const inCase = isTimeoutText(message) && !message.startsWith(MODULE_LEVEL_TIMEOUT);
  return errorResult(run, message, response.error_at, inCase ? lastInputAt(run, run.rows.length) : null);
}

function acceptedResult(run: Run): ConsoleResult {
  const only = run.plan.mode === 'run' ? run.rows[0] : undefined;
  const input = lastInputAt(run, 0);
  return {
    kind: 'accepted',
    ...run.shared,
    focus: only && input ? { label: input.label, inputs: input.inputs, actual: only.actual, expected: only.expected, stdout: only.stdout } : null,
  };
}

export function consoleResultOf(plan: RunPlan, response: RunResponse): ConsoleResult {
  const rows = response.results ?? [];
  const shared: Shared = {
    mode: plan.mode,
    runtimeMs: rows.reduce((sum, row) => sum + row.elapsed_ms, 0),
    counts: plan.mode === 'submit' ? { correct: response.total_correct, total: response.total_testcases } : null,
    stdout: stdoutOf(rows),
  };
  const run: Run = { plan, rows, shared };
  if (response.compile_error) return { kind: 'compile-error', ...failureOf(run, response.compile_error, response.error_at, null) };
  if (plan.custom) return customResult(run, response);
  const failedAt = rows.findIndex((row) => !row.pass);
  if (failedAt >= 0) return failedCaseResult(run, rows[failedAt], failedAt);
  if (response.runtime_error !== undefined || !response.run_success) return brokenRunResult(run, response);
  return acceptedResult(run);
}

/** A runner that could not run at all is not a verdict: the screen says the run failed. */
export function consoleResultOfFailure(error: unknown): ConsoleResult {
  return { kind: 'run-failed', message: error instanceof Error ? error.message : String(error) };
}
