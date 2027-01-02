// Environment-aware app config. The "environment" is an inlined EXPO_PUBLIC_*
// value (there are no EAS build profiles — runtime is Expo Go via eas update),
// matching how the logging envs are configured.
//
// `initialRoute` is consumed by app/+native-intent.ts to cold-start the app on a
// chosen screen (no redirect flash). The review default is the LeetCode lecture
// list so the app never strands reviewers inside Storybook.

import { Logger } from '@lib/logging';
import type { Href } from 'expo-router';
import { devRuntimeConfig } from '../core/devRuntimeConfig';
import { resolveInitialRoute } from '../core/resolveInitialRoute';
export type AppEnv = 'development' | 'staging' | 'production';
export const appEnv: AppEnv =
// eslint-disable-next-line no-restricted-syntax -- local escape; switching to Zod/guards would not improve runtime safety here
process.env.EXPO_PUBLIC_APP_ENV as AppEnv | undefined ?? (__DEV__ ? 'development' : 'production');

// A concrete app route, expressed as a string (the string branch of the
// typed-routes `Href`). This lets `initialRoute` flow straight into
// `router.push(...)` with no cast, while staying assignable to `string` for the
// raw-path consumer (`app/+native-intent.ts`).
export type RoutePath = Href & string;
type EnvConfig = {
  /** Route the app opens on at cold start (e.g. '/leetcode/two-sum'). */
  initialRoute?: RoutePath;
  /**
   * Base URL of the agent backend (the BFF that fronts OpenCode + the
   * attachment-conversion service). The in-app chat (`features/agent`) talks to
   * `${agentBaseUrl}/api/convert`.
   * Defaults to a local backend in dev; override at publish time with
   * EXPO_PUBLIC_AGENT_BASE_URL (e.g. the Tailscale URL of the Oracle box).
   */
  agentBaseUrl?: string;
  /**
   * WebSocket URL of the coding-agent orchestration server (backend
   * remote-chat-agent-contracts), the `ws(s)://host/ws?token=<secret>` endpoint
   * the coding-agent client connects to for orchestration RPC. Defaults to
   * unset; override at publish time with EXPO_PUBLIC_CODING_AGENT_WS_URL.
   */
  codingAgentWsUrl?: string;
  /**
   * Endpoint of the optional agentation-mcp server the host agentation feature
   * posts annotations to. When unset, annotations stay local (in-memory +
   * clipboard). Override at publish time with EXPO_PUBLIC_AGENTATION_ENDPOINT.
   */
  agentationEndpoint?: string;
  /**
   * Base URL of leetcode-backend (backend/leetcode-backend), the session-owning
   * service both platforms call identically — there is no more
   * platform-specific auth path. Defaults to a local backend in dev;
   * override at publish time with EXPO_PUBLIC_LEETCODE_BACKEND_BASE_URL
   * (e.g. the Tailscale URL of the Oracle box running backend/leetcode-backend).
   */
  leetcodeBackendBaseUrl?: string;
  /**
   * Bearer token sent as `Authorization: Bearer <token>` on every
   * leetcode-backend request (see requireBearerToken.ts) -- that service's
   * usage routes stopped accepting unauthenticated requests once a public
   * Tailscale Funnel made them reachable beyond the tailnet. Unset in local
   * dev (the local backend enforces the same check; set both to matching
   * values to exercise it locally). Override at publish time with
   * EXPO_PUBLIC_LEETCODE_BACKEND_TOKEN.
   */
  leetcodeBackendToken?: string;
  /**
   * Base URL of the reporting service (backend/reporting-service), the read-only
   * metrics/headroom/plans/runs API behind the agent dashboards. Defaults to
   * unset (the dashboards then show their honest not-configured empty state);
   * override at publish time with EXPO_PUBLIC_REPORTING_BASE_URL (e.g. the
   * Tailscale URL of the Oracle box running backend/reporting-service).
   */
  reportingBaseUrl?: string;
  /**
   * URL of the static perf report (`wf perf report --out`, published by the CI Pages job as
   * perf/report.json). Defaults to the Pages site; override with EXPO_PUBLIC_PERF_REPORT_URL.
   */
  perfReportUrl?: string;
  /**
   * URL of the static CI report (`wf ci db report --out`, published by the CI Pages job as ci/report.json).
   * Defaults to the Pages site; override with EXPO_PUBLIC_CI_REPORT_URL.
   */
  ciReportUrl?: string;
  /** The address the dashboards site is published at (`EXPO_PUBLIC_SITE_URL`); sign-in returns to it. */
  siteUrl?: string;
  /** The Microsoft app that signs people in to the dashboards site (`EXPO_PUBLIC_ENTRA_CLIENT_ID`, `EXPO_PUBLIC_ENTRA_TENANT_ID`). */
  microsoftSignIn?: { clientId: string; tenantId: string };
  /** ORDS auto-REST endpoint of the health-reports table (`EXPO_PUBLIC_HEALTH_REPORTS_ORDS_BASE_URL`); unset until the database is provisioned. */
  healthReportsOrdsBaseUrl?: string;
  /** ORDS basic-auth user; the reader defaults to `health_rpt` when unset. */
  healthReportsOrdsUser?: string;
  /** ORDS basic-auth password (`EXPO_PUBLIC_HEALTH_REPORTS_ORDS_PASSWORD`); never logged. */
  healthReportsOrdsPassword?: string;
};
const PAGES_PERF_REPORT_URL = 'https://nuesslerm.github.io/mobile-learning-app/perf/report.json';
const PAGES_CI_REPORT_URL = 'https://nuesslerm.github.io/mobile-learning-app/ci/report.json';
const CONFIG: Record<AppEnv, EnvConfig> = {
  development: {
    perfReportUrl: PAGES_PERF_REPORT_URL,
    ciReportUrl: PAGES_CI_REPORT_URL,
    agentBaseUrl: 'http://localhost:8787',
    leetcodeBackendBaseUrl: 'http://localhost:8789',
    // Not a secret: the seed a local backend starts with (VM_GATEWAY_AUTH_SEED=local-e2e-token). The override
    // below replaces it; overrides only seemed to vanish because Metro's cache ignored them (metro.config.ts).
    leetcodeBackendToken: 'local-e2e-token'
  },
  // Staging/review builds boot at the LeetCode lecture list by default. Use
  // EXPO_PUBLIC_INITIAL_ROUTE for a one-off screen-specific preview.
  staging: {
    initialRoute: '/',
    perfReportUrl: PAGES_PERF_REPORT_URL,
    ciReportUrl: PAGES_CI_REPORT_URL
  },
  production: {
    initialRoute: '/',
    perfReportUrl: PAGES_PERF_REPORT_URL,
    ciReportUrl: PAGES_CI_REPORT_URL
  }
};

// EXPO_PUBLIC_* overrides the per-env defaults when set, so the target screen
// and agent backend can be changed at publish time without a code change.
export const appConfig: EnvConfig = {
  ...CONFIG[appEnv],
  ...(process.env.EXPO_PUBLIC_AGENT_BASE_URL ? {
    agentBaseUrl: process.env.EXPO_PUBLIC_AGENT_BASE_URL
  } : {}),
  ...(process.env.EXPO_PUBLIC_AGENTATION_ENDPOINT ? {
    agentationEndpoint: process.env.EXPO_PUBLIC_AGENTATION_ENDPOINT
  } : {}),
  ...(process.env.EXPO_PUBLIC_CODING_AGENT_WS_URL ? {
    codingAgentWsUrl: process.env.EXPO_PUBLIC_CODING_AGENT_WS_URL
  } : {}),
  ...(process.env.EXPO_PUBLIC_LEETCODE_BACKEND_BASE_URL ? {
    leetcodeBackendBaseUrl: process.env.EXPO_PUBLIC_LEETCODE_BACKEND_BASE_URL
  } : {}),
  ...(process.env.EXPO_PUBLIC_LEETCODE_BACKEND_TOKEN ? {
    leetcodeBackendToken: process.env.EXPO_PUBLIC_LEETCODE_BACKEND_TOKEN
  } : {}),
  ...(process.env.EXPO_PUBLIC_REPORTING_BASE_URL ? {
    reportingBaseUrl: process.env.EXPO_PUBLIC_REPORTING_BASE_URL
  } : {}),
  ...(process.env.EXPO_PUBLIC_PERF_REPORT_URL ? {
    perfReportUrl: process.env.EXPO_PUBLIC_PERF_REPORT_URL
  } : {}),
  ...(process.env.EXPO_PUBLIC_CI_REPORT_URL ? {
    ciReportUrl: process.env.EXPO_PUBLIC_CI_REPORT_URL
  } : {}),
  ...(process.env.EXPO_PUBLIC_SITE_URL ? {
    siteUrl: process.env.EXPO_PUBLIC_SITE_URL
  } : {}),
  ...(process.env.EXPO_PUBLIC_ENTRA_CLIENT_ID && process.env.EXPO_PUBLIC_ENTRA_TENANT_ID ? {
    microsoftSignIn: { clientId: process.env.EXPO_PUBLIC_ENTRA_CLIENT_ID, tenantId: process.env.EXPO_PUBLIC_ENTRA_TENANT_ID }
  } : {}),
  ...(process.env.EXPO_PUBLIC_HEALTH_REPORTS_ORDS_BASE_URL ? {
    healthReportsOrdsBaseUrl: process.env.EXPO_PUBLIC_HEALTH_REPORTS_ORDS_BASE_URL
  } : {}),
  ...(process.env.EXPO_PUBLIC_HEALTH_REPORTS_ORDS_USER ? {
    healthReportsOrdsUser: process.env.EXPO_PUBLIC_HEALTH_REPORTS_ORDS_USER
  } : {}),
  ...(process.env.EXPO_PUBLIC_HEALTH_REPORTS_ORDS_PASSWORD ? {
    healthReportsOrdsPassword: process.env.EXPO_PUBLIC_HEALTH_REPORTS_ORDS_PASSWORD
  } : {}),
  // eslint-disable-next-line no-restricted-syntax -- local escape; switching to Zod/guards would not improve runtime safety here
  initialRoute: resolveInitialRoute({
    file: appEnv !== 'production' ? devRuntimeConfig.initial_route : null,
    envVar: process.env.EXPO_PUBLIC_INITIAL_ROUTE,
    perEnvDefault: CONFIG[appEnv].initialRoute,
    isProduction: appEnv === 'production'
  }) as RoutePath | undefined
};
Logger.info('config.resolve', {
  appEnv,
  initialRoute: appConfig.initialRoute ?? null,
  agentBaseUrl: appConfig.agentBaseUrl ?? null,
  agentationEndpoint: appConfig.agentationEndpoint ?? null,
  codingAgentWsUrl: appConfig.codingAgentWsUrl ?? null,
  leetcodeBackendBaseUrl: appConfig.leetcodeBackendBaseUrl ?? null,
  reportingBaseUrl: appConfig.reportingBaseUrl ?? null,
  perfReportUrl: appConfig.perfReportUrl ?? null,
  ciReportUrl: appConfig.ciReportUrl ?? null
});