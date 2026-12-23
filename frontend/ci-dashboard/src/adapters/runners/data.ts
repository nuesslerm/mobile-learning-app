import { parseRunners, parseRunnersIndex } from "../../core/runners";
import { preview, readJson } from "../data";

// the preview reads the recorded run beside the tests; the Pages build publishes the real files under ci/runners/
const base = preview ? "src/testing/runners/" : "ci/runners/";
export const runnersUrl = (file: string) => new URL(`${base}${file}`, document.baseURI).href;

export async function readRunnersIndex(signal: AbortSignal) {
  return parseRunnersIndex(await readJson<unknown>(runnersUrl("index.json"), signal));
}

export async function readRunners(runId: string, signal: AbortSignal) {
  if (!/^\d+$/.test(runId)) throw new Error(`not a run id: ${runId}`);
  return parseRunners(await readJson<unknown>(runnersUrl(`${runId}.json`), signal));
}
