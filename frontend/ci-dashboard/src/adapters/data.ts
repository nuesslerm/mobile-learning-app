import { tracedFetch } from "@lib/tracing";
import { useEffect, useState } from "react";

import { parseSnapshot, type Job, type Run } from "../core/contracts";

export const repository = "nuesslerm/mobile-learning-app";
export const snapshotUrl = new URL("metrics.v1.json", document.baseURI).href;
const api = `https://api.github.com/repos/${repository}/actions`;
export const preview = import.meta.env.VITE_CI_DASHBOARD_PREVIEW === "true";

export function usePolling<T>(read: (signal: AbortSignal) => Promise<T>, interval: number) {
  const [result, setResult] = useState<{ value?: T; unavailable?: boolean }>({});
  useEffect(() => {
    const controller = new AbortController();
    let timeout: ReturnType<typeof setTimeout>;
    async function refresh() {
      try {
        const value = await read(controller.signal);
        if (!controller.signal.aborted) setResult({ value });
      } catch {
        if (!controller.signal.aborted) setResult((previous) => ({ ...previous, unavailable: true }));
      }
      if (!controller.signal.aborted) timeout = setTimeout(() => { void refresh(); }, interval);
    }
    void refresh();
    return () => {
      controller.abort();
      clearTimeout(timeout);
    };
  }, [read, interval]);
  return result;
}

export async function readJson<T>(url: string, signal: AbortSignal): Promise<T> {
  const response = await tracedFetch(url, { signal, cache: "no-cache" });
  if (!response.ok) throw new Error(`Request failed (${response.status})`);
  return response.json();
}

export async function readSnapshot(signal: AbortSignal) {
  return parseSnapshot(await readJson<unknown>(snapshotUrl, signal));
}

export async function readRuns(signal: AbortSignal) {
  if (preview) return readJson<{ workflow_runs: Run[] }>("preview-runs.json", signal);
  return readJson<{ workflow_runs: Run[] }>(`${api}/runs?branch=dev&per_page=100`, signal);
}

export async function readJobs(id: string, signal: AbortSignal) {
  if (preview) {
    const example = await readJson<{ runId: string; jobs: Job[] }>("preview-jobs.json", signal);
    if (example.runId === id) return example;
  }
  const pages = [];
  for (let page = 1; page <= 4; page += 1) {
    const data = await readJson<{ jobs: Job[]; total_count: number }>(`${api}/runs/${id}/jobs?per_page=100&page=${page}`, signal);
    pages.push(...data.jobs);
    if (pages.length >= data.total_count) break;
  }
  return { jobs: pages };
}

export const shortDate = new Intl.DateTimeFormat("en", { month: "short", day: "numeric" });
export const shortTime = new Intl.DateTimeFormat("en", { hour: "2-digit", minute: "2-digit" });
