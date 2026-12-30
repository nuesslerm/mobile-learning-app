import { afterEach, describe, expect, it, vi } from 'vitest';

const KEYS = ['EXPO_PUBLIC_APP_ENV', 'EXPO_PUBLIC_AGENT_BASE_URL', 'EXPO_PUBLIC_REPORTING_BASE_URL', 'EXPO_PUBLIC_PERF_REPORT_URL', 'EXPO_PUBLIC_CI_REPORT_URL', 'EXPO_PUBLIC_INITIAL_ROUTE', 'EXPO_PUBLIC_ENTRA_CLIENT_ID', 'EXPO_PUBLIC_ENTRA_TENANT_ID'];

async function load(env: Record<string, string>) {
  vi.resetModules();
  for (const key of KEYS) delete process.env[key];
  Object.assign(process.env, env);
  (globalThis as { __DEV__?: boolean }).__DEV__ = false;
  return import('../appConfig');
}

describe('app config', () => {
  afterEach(() => {
    for (const key of KEYS) delete process.env[key];
  });

  it('given the development environment, when loaded, then the local backend defaults apply', async () => {
    const { appConfig, appEnv } = await load({ EXPO_PUBLIC_APP_ENV: 'development' });

    expect(appEnv).toBe('development');
    expect(appConfig.agentBaseUrl).toBe('http://localhost:8787');
  });

  it('given an EXPO_PUBLIC override, when loaded, then it replaces the per-environment default and unset ones stay absent', async () => {
    const { appConfig } = await load({ EXPO_PUBLIC_APP_ENV: 'development', EXPO_PUBLIC_AGENT_BASE_URL: 'https://agent.example' });

    expect(appConfig.agentBaseUrl).toBe('https://agent.example');
    expect(appConfig.reportingBaseUrl).toBeUndefined();
  });

  it('given production, when loaded, then the root route is the initial route', async () => {
    const { appConfig } = await load({ EXPO_PUBLIC_APP_ENV: 'production' });

    expect(appConfig.initialRoute).toBe('/');
  });

  it('given no perf report override, when loaded, then the Pages perf report is used, and an override replaces it', async () => {
    const byDefault = await load({ EXPO_PUBLIC_APP_ENV: 'production' });
    const overridden = await load({ EXPO_PUBLIC_APP_ENV: 'production', EXPO_PUBLIC_PERF_REPORT_URL: 'https://perf.example/report.json' });

    expect(byDefault.appConfig.perfReportUrl).toBe('https://nuesslerm.github.io/mobile-learning-app/perf/report.json');
    expect(overridden.appConfig.perfReportUrl).toBe('https://perf.example/report.json');
  });

  it('given no CI report override, when loaded, then the Pages CI report is used, and an override replaces it', async () => {
    const byDefault = await load({ EXPO_PUBLIC_APP_ENV: 'production' });
    const overridden = await load({ EXPO_PUBLIC_APP_ENV: 'production', EXPO_PUBLIC_CI_REPORT_URL: 'https://ci.example/report.json' });

    expect(byDefault.appConfig.ciReportUrl).toBe('https://nuesslerm.github.io/mobile-learning-app/ci/report.json');
    expect(overridden.appConfig.ciReportUrl).toBe('https://ci.example/report.json');
  });

  it('given only half of the Microsoft sign-in, when loaded, then there is no sign-in, and both halves make one', async () => {
    const half = await load({ EXPO_PUBLIC_APP_ENV: 'production', EXPO_PUBLIC_ENTRA_CLIENT_ID: 'client' });
    const whole = await load({ EXPO_PUBLIC_APP_ENV: 'production', EXPO_PUBLIC_ENTRA_CLIENT_ID: 'client', EXPO_PUBLIC_ENTRA_TENANT_ID: 'tenant' });

    expect(half.appConfig.microsoftSignIn).toBeUndefined();
    expect(whole.appConfig.microsoftSignIn).toEqual({ clientId: 'client', tenantId: 'tenant' });
  });
});
