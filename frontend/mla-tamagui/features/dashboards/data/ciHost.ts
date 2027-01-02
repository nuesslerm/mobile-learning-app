/** The run's page on the host that runs the CI. */
export const runLogsUrl = (runId: string) => `https://github.com/nuesslerm/mobile-learning-app/actions/runs/${encodeURIComponent(runId)}`;
