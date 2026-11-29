/**
 * Real `ServiceReportScreen` — fetches the health-report history from the
 * ORDS endpoint (`useHealthReportHistory`) and renders the dashboard: a
 * latest-report summary, error/uptime/log-level charts, service status
 * grid, recent logs/traces, and test-tier pass/fail counts.
 *
 * The "not configured" and "unreachable" states are rendered distinctly on
 * purpose: the Autonomous DB hasn't been provisioned yet, so a fresh
 * worktree is expected to show "not configured" indefinitely until that
 * lands — that is not the same operational situation as a real fetch
 * failure against a live endpoint, and the copy says so.
 */

import { Logger } from '@lib/logging';
import {
  errorTrendSeries,
  goldenScreenshotHistory,
  logLevelCounts,
  serviceUptimeSummary,
  summarizeServiceCounts,
  type HealthReport,
  type LogLine,
  type PackageTestResults,
  type RecentErrorSummary,
  type ServiceUptimeSummary,
  type SpanLine,
  type TestTierResult,
} from '../domain';
import { useSkin, type BadgeProps } from '@lib/skin';
import React from 'react';
import { Pressable, ScrollView } from 'react-native';

import { useHealthReportHistory } from '../state/useHealthReportHistory';

import { DrillDialog, type DrillItem, type DrillState } from './DrillDialog';
import {
  GoldenScreenshotViewer,
  type GoldenScreenshotViewerState,
} from './GoldenScreenshotViewer';

type BadgeTone = NonNullable<BadgeProps['tone']>;

function levelBadgeTone(level: string): BadgeTone {
  const normalized = level.toLowerCase();
  if (normalized === 'error') return 'danger';
  if (normalized === 'warn' || normalized === 'warning') return 'muted';
  return 'outline';
}

function uptimeBarColor(
  percent: number
): 'success' | 'warning' | 'destructive' {
  if (percent === 100) return 'success';
  if (percent > 0) return 'warning';
  return 'destructive';
}

function logLevelColor(level: string): 'destructive' | 'warning' | 'muted' {
  if (level === 'error') return 'destructive';
  if (level === 'warn' || level === 'warning') return 'warning';
  return 'muted';
}

/**
 * Short, recognizable chart-axis labels for each VM app — the full name is
 * already shown in the Services card right below, so the bar chart only
 * needs enough to disambiguate at a glance without gifted-charts truncating
 * mid-word (confirmed: a naive slice() cut a long app name to its first
 * ten characters, which read as garbled overlapping text on a narrow chart).
 */
const SERVICE_SHORT_LABELS: Record<string, string> = {
  'leetcode-backend': 'backend',
  'reporting-service': 'reports',
  'remote-chat-agent': 'agent',
  'leetcode-auth-cookie-capture': 'capture',
  'vm-gateway': 'gateway',
};

function serviceShortLabel(app: string): string {
  return SERVICE_SHORT_LABELS[app] ?? app.slice(0, 8);
}

// ---------------------------------------------------------------------------
// Drill-state builders — each converts a domain slice into the generic
// DrillDialog shape. Kept as pure functions so the drill content for a given
// tap is fully determined by its inputs (easy to reason about, easy to test).
// ---------------------------------------------------------------------------

function buildErrorSnapshotDrill(report: HealthReport): DrillState {
  return {
    title: `Errors — ${report.generatedAt}`,
    items: report.recentErrors.map((e: RecentErrorSummary) => ({
      id: `${report.generatedAt}-${e.source}`,
      title: e.source,
      subtitle: `${e.errorCount} error-level row${e.errorCount === 1 ? '' : 's'} (last ${e.windowHours}h)`,
      badge: {
        label: String(e.errorCount),
        tone: e.errorCount > 0 ? 'danger' : 'success',
      },
      raw: {
        source: e.source,
        windowHours: e.windowHours,
        errorCount: e.errorCount,
        sampleMessages: e.sampleMessages.join(' | ') || '(none)',
        error: e.error ?? '(none)',
      },
    })),
  };
}

function buildUptimeDrill(app: string, reports: HealthReport[]): DrillState {
  const rows = reports
    .map((report) => ({
      report,
      entry: report.services.find((s) => s.app === app),
    }))
    .filter(
      (r): r is { report: HealthReport; entry: typeof r.entry & {} } =>
        r.entry !== undefined
    );

  return {
    title: `${app} — uptime history`,
    items: rows.map(({ report, entry }) => ({
      id: `${app}-${report.generatedAt}`,
      title: report.generatedAt,
      subtitle: entry.reachable ? 'up' : (entry.error ?? 'down'),
      badge: {
        label: entry.reachable ? 'up' : 'down',
        tone: entry.reachable ? 'success' : 'danger',
      },
      raw: {
        generatedAt: report.generatedAt,
        reachable: entry.reachable,
        error: entry.error ?? '(none)',
        containers:
          entry.containers
            ?.map((c) => `${c.name}: ${c.state} (${c.status})`)
            .join(' | ') || '(none reported)',
      },
    })),
  };
}

function buildLogLevelDrill(level: string, lines: LogLine[]): DrillState {
  const filtered = lines.filter((l) => l.level.toLowerCase() === level);
  return {
    title: `${level} logs`,
    items: filtered.map((l, index) => ({
      id: `${level}-${l.dt}-${index}`,
      title: l.module,
      subtitle: l.dt,
      badge: { label: l.level, tone: levelBadgeTone(l.level) },
      raw: { dt: l.dt, level: l.level, module: l.module, message: l.message },
    })),
  };
}

function logLineToDrillItem(line: LogLine, index: number): DrillItem {
  return {
    id: `log-${line.dt}-${index}`,
    title: line.module,
    subtitle: line.dt,
    badge: { label: line.level, tone: levelBadgeTone(line.level) },
    raw: {
      dt: line.dt,
      level: line.level,
      module: line.module,
      message: line.message,
    },
  };
}

function spanToDrillItem(span: SpanLine, index: number): DrillItem {
  return {
    id: `span-${span.dt}-${index}`,
    title: span.name,
    subtitle: `${span.service} — ${span.durationMs}ms`,
    badge:
      span.statusCode !== undefined
        ? {
            label: String(span.statusCode),
            tone:
              span.statusCode >= 500
                ? 'danger'
                : span.statusCode >= 400
                  ? 'muted'
                  : 'success',
          }
        : undefined,
    raw: {
      dt: span.dt,
      service: span.service,
      name: span.name,
      durationMs: span.durationMs,
      statusCode: span.statusCode ?? '(none)',
    },
  };
}

function caseStatusBadgeTone(status: 'passed' | 'failed' | 'skipped'): BadgeTone {
  if (status === 'passed') return 'success';
  if (status === 'failed') return 'danger';
  return 'outline';
}

/** Level-1 list for one package's one non-unit test tier: every case, or a single "unavailable" row. */
function buildTestTierDrill(pkgName: string, tier: TestTierResult): DrillState {
  if (tier.unavailableReason) {
    return {
      title: `${pkgName} — ${tier.tier}`,
      items: [
        {
          id: `${pkgName}-${tier.tier}-unavailable`,
          title: 'Unavailable in this environment',
          subtitle: tier.unavailableReason,
          badge: { label: 'skipped', tone: 'outline' },
          raw: { reason: tier.unavailableReason },
        },
      ],
    };
  }
  const cases = tier.cases ?? [];
  return {
    title: `${pkgName} — ${tier.tier} (${tier.testsPassed ?? '?'}/${tier.testsTotal ?? '?'})`,
    items: cases.map((c, index) => ({
      id: `${pkgName}-${tier.tier}-${index}`,
      title: c.name,
      subtitle: c.suite,
      badge: { label: c.status, tone: caseStatusBadgeTone(c.status) },
      raw: {
        suite: c.suite,
        name: c.name,
        status: c.status,
        durationMs: c.durationMs ?? '(n/a)',
        failureMessage: c.failureMessage ?? '(none)',
      },
    })),
  };
}

// ---------------------------------------------------------------------------
// Charts
// ---------------------------------------------------------------------------

function ErrorTrendChart({
  reports,
  onPointPress,
}: {
  reports: HealthReport[];
  onPointPress: (report: HealthReport) => void;
}) {
  const skin = useSkin();
  const points = errorTrendSeries(reports);

  if (points.length === 0) {
    return (
      <skin.Text variant="muted" testID="ServiceReportScreen-ErrorTrendChart-Empty">
        No history yet.
      </skin.Text>
    );
  }

  const hasErrors = points.some((p) => p.totalErrors > 0);
  const caption = `Total error count across last ${points.length} snapshot${points.length === 1 ? '' : 's'} — tap a point for details`;

  if (points.length === 1) {
    const report = reports[0];
    return (
      <skin.Stack
        surface="raised"
        gap="sm"
        paddingY="sm"
        testID="ServiceReportScreen-ErrorTrendChart"
      >
        <Pressable
          onPress={
            report
              ? () => {
                  onPointPress(report);
                }
              : undefined
          }
          testID="ServiceReportScreen-ErrorTrendChart-SinglePoint-Pressable"
        >
          <skin.Badge label={`${points[0].totalErrors} errors`} tone={hasErrors ? 'danger' : 'success'} testID="ServiceReportScreen-ErrorTrendChart-SinglePoint" />
        </Pressable>
        <skin.Text
          variant="muted"
          testID="ServiceReportScreen-ErrorTrendChart-Caption"
        >
          Total error count across last snapshot — trend needs at least 2 to
          draw a line
        </skin.Text>
      </skin.Stack>
    );
  }

  // errorTrendSeries returns oldest-first (chart order); reports is newest-first.
  const oldestFirstReports = [...reports].reverse();

  return (
    <skin.Stack surface="raised" testID="ServiceReportScreen-ErrorTrendChart">
      <skin.LineChart
        data={points.map((p, index) => ({
          value: p.totalErrors,
          onPress: () => {
            const report = oldestFirstReports[index];
            if (report) onPointPress(report);
          },
        }))}
        color={hasErrors ? 'destructive' : 'success'}
        testID="ServiceReportScreen-ErrorTrendChart-LineChart"
      />
      <skin.Text
        variant="muted"
        testID="ServiceReportScreen-ErrorTrendChart-Caption"
      >
        {caption}
      </skin.Text>
    </skin.Stack>
  );
}

function ServiceUptimeChart({
  summary,
  onBarPress,
}: {
  summary: ServiceUptimeSummary[];
  onBarPress: (app: string) => void;
}) {
  const skin = useSkin();
  if (summary.length === 0) {
    return (
      <skin.Text variant="muted" testID="ServiceReportScreen-UptimeChart-Empty">
        No service history yet.
      </skin.Text>
    );
  }
  return (
    <skin.Stack surface="raised" testID="ServiceReportScreen-UptimeChart">
      <skin.BarChart
        data={summary.map((s) => ({
          label: serviceShortLabel(s.app),
          value: s.upPercent,
          color: uptimeBarColor(s.upPercent),
          onPress: () => {
            onBarPress(s.app);
          },
        }))}
        testID="ServiceReportScreen-UptimeChart-BarChart"
      />
      <skin.Text variant="muted" testID="ServiceReportScreen-UptimeChart-Caption">
        {`Uptime % across last ${summary[0]?.totalCount ?? 0} snapshot(s) per service — tap a bar for details`}
      </skin.Text>
    </skin.Stack>
  );
}

function LogLevelsChart({
  lines,
  onSlicePress,
}: {
  lines: LogLine[];
  onSlicePress: (level: string) => void;
}) {
  const skin = useSkin();
  const counts = logLevelCounts(lines);
  if (counts.length === 0) {
    return (
      <skin.Text variant="muted" testID="ServiceReportScreen-LogLevelsChart-Empty">
        No recent log activity.
      </skin.Text>
    );
  }
  return (
    <skin.Stack surface="raised" testID="ServiceReportScreen-LogLevelsChart">
      <skin.PieChart
        data={counts.map((c) => ({
          label: c.level,
          value: c.count,
          color: logLevelColor(c.level),
          onPress: () => {
            onSlicePress(c.level);
          },
        }))}
        testID="ServiceReportScreen-LogLevelsChart-PieChart"
      />
      <skin.Text variant="muted" testID="ServiceReportScreen-LogLevelsChart-Caption">
        Recent log lines by level — tap a slice or legend row for details
      </skin.Text>
    </skin.Stack>
  );
}

// ---------------------------------------------------------------------------
// Lists
// ---------------------------------------------------------------------------

function ServiceStatusGrid({
  report,
  onServicePress,
}: {
  report: HealthReport;
  onServicePress: (app: string) => void;
}) {
  const skin = useSkin();
  return (
    <skin.Stack gap="sm" testID="ServiceReportScreen-ServiceStatusGrid">
      {report.services.map((service) => (
        <skin.ListItem
          key={service.app}
          onPress={() => {
            onServicePress(service.app);
          }}
          testID={`ServiceReportScreen-ServiceRow-${service.app}`}
        >
          <skin.Stack testID={`ServiceReportScreen-ServiceRow-${service.app}-Row`}>
            <skin.Stack
              gap={2}
              testID={`ServiceReportScreen-ServiceRow-${service.app}-Info`}
            >
              <skin.Text
                variant="strong"
                testID={`ServiceReportScreen-ServiceRow-${service.app}-Name`}
              >
                {service.app}
              </skin.Text>
              {service.containers?.map((container) => (
                <skin.Text
                  key={container.name}
                  variant="muted"
                  testID={`ServiceReportScreen-ServiceRow-${service.app}-Container-${container.name}`}
                >
                  {`${container.name} — ${container.state} (${container.status})`}
                </skin.Text>
              ))}
              {service.error ? (
                <skin.Text
                  variant="muted"
                  testID={`ServiceReportScreen-ServiceRow-${service.app}-Error`}
                >
                  {service.error}
                </skin.Text>
              ) : null}
            </skin.Stack>
            <skin.Badge label={service.reachable ? 'up' : 'down'} tone={service.reachable ? 'success' : 'danger'} testID={`ServiceReportScreen-ServiceRow-${service.app}-Badge`} />
          </skin.Stack>
        </skin.ListItem>
      ))}
    </skin.Stack>
  );
}

function RecentLogsList({
  lines,
  onLinePress,
}: {
  lines: LogLine[];
  onLinePress: (item: DrillItem) => void;
}) {
  const skin = useSkin();
  if (lines.length === 0) {
    return (
      <skin.Text variant="muted" testID="ServiceReportScreen-RecentLogs-Empty">
        No recent log activity.
      </skin.Text>
    );
  }

  return (
    <skin.Stack gap="sm" testID="ServiceReportScreen-RecentLogs-List">
      {lines.map((line, index) => (
        <skin.ListItem
          // eslint-disable-next-line react/no-array-index-key -- dt/module/message can repeat; index disambiguates
          key={`${line.dt}-${index}`}
          onPress={() => {
            onLinePress(logLineToDrillItem(line, index));
          }}
          testID={`ServiceReportScreen-RecentLogs-Row-${index}`}
        >
          <skin.Stack
            gap="xs"
            testID={`ServiceReportScreen-RecentLogs-Row-${index}-Content`}
          >
            <skin.Stack
              gap="sm"
              testID={`ServiceReportScreen-RecentLogs-Row-${index}-Header`}
            >
              <skin.Stack
                gap="sm"
                testID={`ServiceReportScreen-RecentLogs-Row-${index}-Meta`}
              >
                <skin.Badge label={line.level} tone={levelBadgeTone(line.level)} testID={`ServiceReportScreen-RecentLogs-Row-${index}-LevelBadge`} />
                <skin.Text
                  variant="strong"
                  testID={`ServiceReportScreen-RecentLogs-Row-${index}-Module`}
                >
                  {line.module}
                </skin.Text>
              </skin.Stack>
              <skin.Text
                variant="muted"
                testID={`ServiceReportScreen-RecentLogs-Row-${index}-Timestamp`}
              >
                {line.dt}
              </skin.Text>
            </skin.Stack>
            <skin.Text
              testID={`ServiceReportScreen-RecentLogs-Row-${index}-Message`}
            >
              {line.message}
            </skin.Text>
          </skin.Stack>
        </skin.ListItem>
      ))}
    </skin.Stack>
  );
}

function RecentTracesList({
  spans,
  onSpanPress,
}: {
  spans: SpanLine[];
  onSpanPress: (item: DrillItem) => void;
}) {
  const skin = useSkin();
  if (spans.length === 0) {
    return (
      <skin.Text variant="muted" testID="ServiceReportScreen-RecentTraces-Empty">
        No recent trace activity.
      </skin.Text>
    );
  }

  return (
    <skin.Stack gap="sm" testID="ServiceReportScreen-RecentTraces-List">
      {spans.map((span, index) => (
        <skin.ListItem
          // eslint-disable-next-line react/no-array-index-key -- dt/service/name can repeat; index disambiguates
          key={`${span.dt}-${index}`}
          onPress={() => {
            onSpanPress(spanToDrillItem(span, index));
          }}
          testID={`ServiceReportScreen-RecentTraces-Row-${index}`}
        >
          <skin.Stack
            gap="sm"
            testID={`ServiceReportScreen-RecentTraces-Row-${index}-Row`}
          >
            <skin.Stack
              gap={2}
              testID={`ServiceReportScreen-RecentTraces-Row-${index}-Info`}
            >
              <skin.Text
                variant="strong"
                testID={`ServiceReportScreen-RecentTraces-Row-${index}-Name`}
              >
                {span.name}
              </skin.Text>
              <skin.Text
                variant="muted"
                testID={`ServiceReportScreen-RecentTraces-Row-${index}-Meta`}
              >
                {`${span.service} · ${span.dt}`}
              </skin.Text>
            </skin.Stack>
            <skin.Badge label={`${span.durationMs}ms`} tone={
                span.statusCode !== undefined && span.statusCode >= 400
                  ? 'danger'
                  : 'success'
              } testID={`ServiceReportScreen-RecentTraces-Row-${index}-Duration`} />
          </skin.Stack>
        </skin.ListItem>
      ))}
    </skin.Stack>
  );
}

function TestTierSummary({ report }: { report: HealthReport }) {
  const skin = useSkin();
  if (!report.tests || report.tests.length === 0) return null;
  return (
    <skin.Stack gap="sm" testID="ServiceReportScreen-TestTierSummary">
      {report.tests.map((pkg) => (
        <skin.Stack
          key={pkg.pkgName}
          gap="xs"
          testID={`ServiceReportScreen-TestTierSummary-${pkg.pkgName}`}
        >
          <skin.Text
            variant="strong"
            testID={`ServiceReportScreen-TestTierSummary-${pkg.pkgName}-Name`}
          >
            {pkg.pkgName}
          </skin.Text>
          {pkg.tiers.map((tier) => (
            <skin.Stack
              key={tier.tier}
              testID={`ServiceReportScreen-TestTierSummary-${pkg.pkgName}-${tier.tier}`}
            >
              <skin.Text
                variant="muted"
                testID={`ServiceReportScreen-TestTierSummary-${pkg.pkgName}-${tier.tier}-Label`}
              >
                {tier.tier}
              </skin.Text>
              <skin.Badge label={`${tier.testsPassed ?? '?'}/${tier.testsTotal ?? '?'} tests`} tone={tier.ranOk ? 'success' : 'danger'} testID={`ServiceReportScreen-TestTierSummary-${pkg.pkgName}-${tier.tier}-Badge`} />
            </skin.Stack>
          ))}
        </skin.Stack>
      ))}
    </skin.Stack>
  );
}

/**
 * Runbook/e2e/integration/flow coverage, broken down by test suite and test
 * case (deliberately excludes the `unit` tier -- that stays in the plain
 * pass/fail counts above). Tapping a tier row opens the shared DrillDialog
 * at Level 1 (every case in that tier); a case row drills to Level 2
 * (formatted detail) and "View raw JSON" to Level 3, exactly like every
 * other entry point on this screen.
 */
function TestCoverageList({
  tests,
  onTierPress,
}: {
  tests: PackageTestResults[];
  onTierPress: (pkgName: string, tier: TestTierResult) => void;
}) {
  const skin = useSkin();
  const rows = tests.flatMap((pkg) =>
    pkg.tiers
      // `golden` gets its own dedicated card (GoldenScreenshotsList) with an
      // image-aware viewer, rather than this generic raw-field drill.
      .filter((tier) => tier.tier !== 'unit' && tier.tier !== 'golden')
      .map((tier) => ({ pkgName: pkg.pkgName, tier }))
  );

  if (rows.length === 0) {
    return (
      <skin.Text variant="muted" testID="ServiceReportScreen-TestCoverage-Empty">
        No e2e, integration, flow or runbook-proxy tiers recorded.
      </skin.Text>
    );
  }

  return (
    <skin.Stack gap="sm" testID="ServiceReportScreen-TestCoverage-List">
      {rows.map(({ pkgName, tier }) => (
        <skin.ListItem
          key={`${pkgName}-${tier.tier}`}
          onPress={() => {
            onTierPress(pkgName, tier);
          }}
          testID={`ServiceReportScreen-TestCoverage-Row-${pkgName}-${tier.tier}`}
        >
          <skin.Stack
            testID={`ServiceReportScreen-TestCoverage-Row-${pkgName}-${tier.tier}-Row`}
          >
            <skin.Stack
              gap={2}
              testID={`ServiceReportScreen-TestCoverage-Row-${pkgName}-${tier.tier}-Info`}
            >
              <skin.Text
                variant="strong"
                testID={`ServiceReportScreen-TestCoverage-Row-${pkgName}-${tier.tier}-Name`}
              >
                {pkgName}
              </skin.Text>
              <skin.Text
                variant="muted"
                testID={`ServiceReportScreen-TestCoverage-Row-${pkgName}-${tier.tier}-Tier`}
              >
                {tier.tier}
              </skin.Text>
            </skin.Stack>
            <skin.Badge label={tier.unavailableReason
                ? 'skipped'
                : `${tier.testsPassed ?? '?'}/${tier.testsTotal ?? '?'}`} tone={
                tier.unavailableReason
                  ? 'outline'
                  : tier.ranOk
                    ? 'success'
                    : 'danger'
              } testID={`ServiceReportScreen-TestCoverage-Row-${pkgName}-${tier.tier}-Badge`} />
          </skin.Stack>
        </skin.ListItem>
      ))}
    </skin.Stack>
  );
}

/**
 * Every `golden`-tier case across all packages in the latest report, tapping
 * a row opens `GoldenScreenshotViewer` — a history + compare + comments
 * surface — rather than the generic raw-field drill every other tier uses.
 */
function GoldenScreenshotsList({
  tests,
  onCasePress,
}: {
  tests: PackageTestResults[];
  onCasePress: (pkgName: string, suite: string, name: string) => void;
}) {
  const skin = useSkin();
  const rows = tests.flatMap((pkg) => {
    const tier = pkg.tiers.find((t) => t.tier === 'golden');
    return (tier?.cases ?? []).map((testCase) => ({
      pkgName: pkg.pkgName,
      testCase,
    }));
  });

  if (rows.length === 0) {
    return (
      <skin.Text
        variant="muted"
        testID="ServiceReportScreen-GoldenScreenshots-Empty"
      >
        No golden screenshot tier recorded.
      </skin.Text>
    );
  }

  return (
    <skin.Stack gap="sm" testID="ServiceReportScreen-GoldenScreenshots-List">
      {rows.map(({ pkgName, testCase }) => (
        <skin.ListItem
          key={`${pkgName}-${testCase.suite}-${testCase.name}`}
          onPress={() => {
            onCasePress(pkgName, testCase.suite, testCase.name);
          }}
          testID={`ServiceReportScreen-GoldenScreenshots-Row-${pkgName}-${testCase.name}`}
        >
          <skin.Stack
            testID={`ServiceReportScreen-GoldenScreenshots-Row-${pkgName}-${testCase.name}-Row`}
          >
            <skin.Stack
              gap={2}
              testID={`ServiceReportScreen-GoldenScreenshots-Row-${pkgName}-${testCase.name}-Info`}
            >
              <skin.Text
                variant="strong"
                testID={`ServiceReportScreen-GoldenScreenshots-Row-${pkgName}-${testCase.name}-Name`}
              >
                {testCase.name}
              </skin.Text>
              <skin.Text
                variant="muted"
                testID={`ServiceReportScreen-GoldenScreenshots-Row-${pkgName}-${testCase.name}-Suite`}
              >
                {testCase.suite}
              </skin.Text>
            </skin.Stack>
            <skin.Badge label={testCase.status} tone={caseStatusBadgeTone(testCase.status)} testID={`ServiceReportScreen-GoldenScreenshots-Row-${pkgName}-${testCase.name}-Badge`} />
          </skin.Stack>
        </skin.ListItem>
      ))}
    </skin.Stack>
  );
}

function RefreshButton({
  onPress,
  testID,
}: {
  onPress: () => void;
  testID: string;
}) {
  const skin = useSkin();
  return (
    <skin.Button
      label="Refresh"
      size="regular"
      testID={testID}
      onPress={() => {
        Logger.info('service_report.refresh_pressed');
        onPress();
      }}
    />
  );
}

function HealthReportDashboard({
  reports,
  onRefresh,
}: {
  reports: HealthReport[];
  onRefresh: () => void;
}) {
  const skin = useSkin();
  const [drill, setDrill] = React.useState<DrillState>(null);
  const [goldenViewer, setGoldenViewer] =
    React.useState<GoldenScreenshotViewerState>(null);

  const goldenHistory = React.useMemo(
    () =>
      goldenViewer
        ? goldenScreenshotHistory(
            reports,
            goldenViewer.pkgName,
            goldenViewer.suite,
            goldenViewer.name
          )
        : [],
    [goldenViewer, reports]
  );

  const selectItem = React.useCallback((item: DrillItem) => {
    setDrill((prev) =>
      prev ? { ...prev, selected: item, showRaw: false } : prev
    );
  }, []);
  const showRaw = React.useCallback(() => {
    setDrill((prev) => (prev ? { ...prev, showRaw: true } : prev));
  }, []);
  const goBack = React.useCallback(() => {
    setDrill((prev) => {
      if (!prev) return prev;
      if (prev.showRaw) return { ...prev, showRaw: false };
      if (prev.selected) return { ...prev, selected: undefined };
      return prev;
    });
  }, []);
  const closeDrill = React.useCallback(() => {
    setDrill(null);
  }, []);

  const latest = reports[0];
  if (!latest) {
    return (
      <skin.Stack gap="lg" padding={32} testID="ServiceReportScreen">
        <skin.Text variant="muted" testID="ServiceReportScreen-EmptyText">
          No health reports available yet.
        </skin.Text>
        <RefreshButton
          onPress={onRefresh}
          testID="ServiceReportScreen-RefreshButton"
        />
      </skin.Stack>
    );
  }

  const counts = summarizeServiceCounts(latest.services);
  const uptimeSummary = serviceUptimeSummary(reports);
  const totalRecentErrors = latest.recentErrors.reduce(
    (sum, e) => sum + e.errorCount,
    0
  );

  return (
    <ScrollView
      style={{ flex: 1 }}
      contentContainerStyle={{ gap: 16, padding: 16 }}
      testID="ServiceReportScreen"
    >
      <skin.Stack testID="ServiceReportScreen-HeaderRow">
        <skin.Text variant="title" testID="ServiceReportScreen-Heading">
          Service health
        </skin.Text>
        <RefreshButton
          onPress={onRefresh}
          testID="ServiceReportScreen-RefreshButton"
        />
      </skin.Stack>

      <skin.Card testID="ServiceReportScreen-SummaryCard">
        <skin.CardHeader>
          <skin.Text variant="heading" testID="ServiceReportScreen-SummaryCard-Title">
            Latest snapshot
          </skin.Text>
          <skin.Text
            variant="muted"
            testID="ServiceReportScreen-SummaryCard-GeneratedAt"
          >
            {`Generated ${latest.generatedAt}`}
          </skin.Text>
        </skin.CardHeader>
        <skin.CardContent gap="md">
          <skin.Stack gap="sm" testID="ServiceReportScreen-SummaryCard-VmOpsRow">
            <skin.Text testID="ServiceReportScreen-SummaryCard-VmOpsLabel">
              vm-ops-api:
            </skin.Text>
            <skin.Badge label={latest.vmOps.reachable ? 'reachable' : 'unreachable'} tone={latest.vmOps.reachable ? 'success' : 'danger'} testID="ServiceReportScreen-SummaryCard-VmOpsBadge" />
          </skin.Stack>
          <skin.Stack gap="md" testID="ServiceReportScreen-SummaryCard-StatRow">
            <skin.StatTile
              icon="server"
              value={`${counts.up}/${counts.total}`}
              label="services up"
            />
            <skin.StatTile
              icon="triangle-alert"
              value={String(totalRecentErrors)}
              label="errors (24h)"
            />
            <skin.StatTile
              icon="clock"
              value={String(reports.length)}
              label="snapshots"
            />
          </skin.Stack>
        </skin.CardContent>
      </skin.Card>

      <skin.Card testID="ServiceReportScreen-ErrorTrendCard">
        <skin.CardHeader>
          <skin.Text variant="heading" testID="ServiceReportScreen-ErrorTrendCard-Title">
            Error trend
          </skin.Text>
        </skin.CardHeader>
        <skin.CardContent>
          <ErrorTrendChart
            reports={reports}
            onPointPress={(report) => {
              setDrill(buildErrorSnapshotDrill(report));
            }}
          />
        </skin.CardContent>
      </skin.Card>

      <skin.Card testID="ServiceReportScreen-UptimeCard">
        <skin.CardHeader>
          <skin.Text variant="heading" testID="ServiceReportScreen-UptimeCard-Title">
            Service uptime
          </skin.Text>
        </skin.CardHeader>
        <skin.CardContent>
          <ServiceUptimeChart
            summary={uptimeSummary}
            onBarPress={(app) => {
              setDrill(buildUptimeDrill(app, reports));
            }}
          />
        </skin.CardContent>
      </skin.Card>

      <skin.Card testID="ServiceReportScreen-LogLevelsCard">
        <skin.CardHeader>
          <skin.Text variant="heading" testID="ServiceReportScreen-LogLevelsCard-Title">
            Log levels
          </skin.Text>
        </skin.CardHeader>
        <skin.CardContent>
          <LogLevelsChart
            lines={latest.recentLogLines ?? []}
            onSlicePress={(level) => {
              setDrill(buildLogLevelDrill(level, latest.recentLogLines ?? []));
            }}
          />
        </skin.CardContent>
      </skin.Card>

      <skin.Card testID="ServiceReportScreen-ServicesCard">
        <skin.CardHeader>
          <skin.Text variant="heading" testID="ServiceReportScreen-ServicesCard-Title">
            Services
          </skin.Text>
        </skin.CardHeader>
        <skin.CardContent>
          <ServiceStatusGrid
            report={latest}
            onServicePress={(app) => {
              setDrill(buildUptimeDrill(app, reports));
            }}
          />
        </skin.CardContent>
      </skin.Card>

      <skin.Card testID="ServiceReportScreen-RecentLogsCard">
        <skin.CardHeader>
          <skin.Text variant="heading" testID="ServiceReportScreen-RecentLogsCard-Title">
            Recent logs
          </skin.Text>
        </skin.CardHeader>
        <skin.CardContent>
          <RecentLogsList
            lines={latest.recentLogLines ?? []}
            onLinePress={(item) => {
              setDrill({ title: item.title, items: [item], selected: item });
            }}
          />
        </skin.CardContent>
      </skin.Card>

      <skin.Card testID="ServiceReportScreen-RecentTracesCard">
        <skin.CardHeader>
          <skin.Text
            variant="heading"
            testID="ServiceReportScreen-RecentTracesCard-Title"
          >
            Recent traces
          </skin.Text>
        </skin.CardHeader>
        <skin.CardContent>
          <RecentTracesList
            spans={latest.recentSpans ?? []}
            onSpanPress={(item) => {
              setDrill({ title: item.title, items: [item], selected: item });
            }}
          />
        </skin.CardContent>
      </skin.Card>

      {latest.tests && latest.tests.length > 0 ? (
        <skin.Card testID="ServiceReportScreen-TestsCard">
          <skin.CardHeader>
            <skin.Text variant="heading" testID="ServiceReportScreen-TestsCard-Title">
              Test tiers
            </skin.Text>
          </skin.CardHeader>
          <skin.CardContent>
            <TestTierSummary report={latest} />
          </skin.CardContent>
        </skin.Card>
      ) : null}

      <skin.Card testID="ServiceReportScreen-GoldenScreenshotsCard">
        <skin.CardHeader>
          <skin.Text
            variant="heading"
            testID="ServiceReportScreen-GoldenScreenshotsCard-Title"
          >
            Golden screenshots
          </skin.Text>
          <skin.Text
            variant="muted"
            testID="ServiceReportScreen-GoldenScreenshotsCard-Subtitle"
          >
            Tap a case to compare against its baseline, browse run history, and
            comment
          </skin.Text>
        </skin.CardHeader>
        <skin.CardContent>
          <GoldenScreenshotsList
            tests={latest.tests ?? []}
            onCasePress={(pkgName, suite, name) => {
              setGoldenViewer({ pkgName, suite, name });
            }}
          />
        </skin.CardContent>
      </skin.Card>

      <skin.Card testID="ServiceReportScreen-TestCoverageCard">
        <skin.CardHeader>
          <skin.Text
            variant="heading"
            testID="ServiceReportScreen-TestCoverageCard-Title"
          >
            Test coverage
          </skin.Text>
          <skin.Text
            variant="muted"
            testID="ServiceReportScreen-TestCoverageCard-Subtitle"
          >
            Runbook / e2e / integration / flow — tap a tier for suite and case
            detail
          </skin.Text>
        </skin.CardHeader>
        <skin.CardContent>
          <TestCoverageList
            tests={latest.tests ?? []}
            onTierPress={(pkgName, tier) => {
              setDrill(buildTestTierDrill(pkgName, tier));
            }}
          />
        </skin.CardContent>
      </skin.Card>

      <DrillDialog
        state={drill}
        onClose={closeDrill}
        onSelect={selectItem}
        onShowRaw={showRaw}
        onBack={goBack}
      />

      <GoldenScreenshotViewer
        state={goldenViewer}
        history={goldenHistory}
        onClose={() => {
          setGoldenViewer(null);
        }}
      />
    </ScrollView>
  );
}

function ServiceReportScreen(): React.ReactElement {
  const skin = useSkin();
  const history = useHealthReportHistory();

  if (history.status === 'loading') {
    return (
      <skin.Stack gap="md" padding={32} testID="ServiceReportScreen">
        <skin.Stack testID="ServiceReportScreen-LoadingIndicator">
          <skin.Spinner accessibilityLabel="Loading" />
        </skin.Stack>
        <skin.Text variant="muted" testID="ServiceReportScreen-LoadingText">
          Loading service health history…
        </skin.Text>
      </skin.Stack>
    );
  }

  if (history.status === 'not-configured') {
    return (
      <skin.Stack gap="lg" padding={32} testID="ServiceReportScreen">
        <skin.Admonition variant="info" title="Not configured yet" testID="ServiceReportScreen-NotConfiguredAdmonition">
          {history.reason}
        </skin.Admonition>
        <RefreshButton
          onPress={history.refresh}
          testID="ServiceReportScreen-RefreshButton"
        />
      </skin.Stack>
    );
  }

  if (history.status === 'unreachable') {
    return (
      <skin.Stack gap="lg" padding={32} testID="ServiceReportScreen">
        <skin.Admonition variant="error" title="Could not reach the health-reports endpoint" testID="ServiceReportScreen-UnreachableAdmonition">
          {history.error}
        </skin.Admonition>
        <RefreshButton
          onPress={history.refresh}
          testID="ServiceReportScreen-RefreshButton"
        />
      </skin.Stack>
    );
  }

  return (
    <HealthReportDashboard
      reports={history.reports}
      onRefresh={history.refresh}
    />
  );
}

export { ServiceReportScreen };
