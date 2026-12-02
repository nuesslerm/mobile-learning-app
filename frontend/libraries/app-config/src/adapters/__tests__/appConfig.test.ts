import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('@lib/logging', () => {
  const Logger: Record<string, unknown> = { info: vi.fn(), warn: vi.fn(), error: vi.fn(), debug: vi.fn() };
  Logger.withError = () => Logger;
  return { Logger };
});

const KEYS = ['EXPO_PUBLIC_APP_ENV', 'EXPO_PUBLIC_AGENT_BASE_URL', 'EXPO_PUBLIC_REPORTING_BASE_URL', 'EXPO_PUBLIC_INITIAL_ROUTE'];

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
});
