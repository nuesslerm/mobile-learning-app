// features/coding-agent/src/domain/workLog.ts
//
// Pure derivation of the work-log rows for a thread's tool activities. Ported
// from references/t3code/apps/mobile/src/lib/threadActivity.ts over our
// `OrchestrationThread` shapes: no `effect`, no IO. Each tool activity is
// sniffed (command / file path / url / mcp server) into a `WorkLogEntry`;
// adjacent entries with the same collapse key merge, and overflow of a group
// folds behind a `work-toggle` row.

import type { ThreadFeedEntry, WorkLogEntry, WorkLogStatus } from './feedTypes';
import type { OrchestrationThreadActivity } from './orchestration';
import { asRecord, asTrimmedString, readPayload, type PayloadFacts } from './toolPayload';

export type { WorkLogEntry, WorkLogKind, WorkLogStatus } from './feedTypes';

export const MAX_VISIBLE_WORK_LOG_ENTRIES = 1;

interface DerivingEntry {
  activityKind: string;
  collapseKey: string | undefined;
  entry: WorkLogEntry;
}

function workLogStatus(
  activity: OrchestrationThreadActivity,
  payload: Record<string, unknown> | null
): WorkLogStatus {
  const status = asTrimmedString(payload?.status);
  if (status === 'inProgress') {
    return 'running';
  }
  if (status === 'failed') {
    return 'failed';
  }
  if (status === 'declined') {
    return 'declined';
  }
  if (status === 'completed') {
    return 'done';
  }
  if (activity.kind === 'tool.failed') {
    return 'failed';
  }
  if (activity.kind === 'tool.declined') {
    return 'declined';
  }
  if (activity.kind === 'tool.started') {
    return 'running';
  }
  if (
    activity.kind.endsWith('.completed') ||
    activity.kind.endsWith('.resolved')
  ) {
    return 'done';
  }
  return 'running';
}

function deriveCollapseKey({ kind, command, files, mcp, url }: PayloadFacts): string | undefined {
  if (kind === 'command' && command !== null) {
    return `command:${command}`;
  }
  if ((kind === 'file_change' || kind === 'file_read') && files.length > 0) {
    return `files:${files.join('\u001f')}`;
  }
  if (kind === 'web_search' && url !== null) {
    return `web:${url}`;
  }
  if (kind === 'mcp' && mcp !== null) {
    return `mcp:${mcp.server}.${mcp.tool}`;
  }
  return undefined;
}

function toDerivingEntry(activity: OrchestrationThreadActivity): DerivingEntry {
  const facts = readPayload(activity.payload);
  const { kind, title, detail, diff, output } = facts;
  const entry: WorkLogEntry = {
    id: activity.id,
    kind,
    title: title ?? activity.summary,
    status: workLogStatus(activity, asRecord(activity.payload)),
    ...(detail !== undefined ? { detail } : {}),
    ...(diff !== undefined ? { diff } : {}),
    ...(output !== undefined ? { output } : {}),
  };
  return {
    activityKind: activity.kind,
    entry,
    collapseKey: deriveCollapseKey(facts),
  };
}

function compareActivities(
  left: OrchestrationThreadActivity,
  right: OrchestrationThreadActivity
): number {
  return (
    left.createdAt.localeCompare(right.createdAt) ||
    (left.sequence ?? 0) - (right.sequence ?? 0) ||
    left.id.localeCompare(right.id)
  );
}

function isWorkToolActivity(activity: OrchestrationThreadActivity): boolean {
  if (activity.tone === 'tool') {
    return true;
  }
  return activity.kind === 'tool.failed' || activity.kind === 'tool.declined';
}

function isTurnDiffUpdatedActivity(
  activity: OrchestrationThreadActivity
): boolean {
  return activity.kind === 'turn.diff.updated';
}

function extractUnifiedDiff(
  payload: Record<string, unknown> | null
): string | undefined {
  if (payload === null || typeof payload.unifiedDiff !== 'string') {
    return undefined;
  }
  if (payload.unifiedDiff.trim().length === 0) {
    return undefined;
  }
  return payload.unifiedDiff;
}

function deriveTurnDiffEntry(
  group: ReadonlyArray<OrchestrationThreadActivity>
): WorkLogEntry | undefined {
  const latest = [...group]
    .filter(isTurnDiffUpdatedActivity)
    .sort(compareActivities)
    .at(-1);
  if (latest === undefined) {
    return undefined;
  }
  const diff = extractUnifiedDiff(asRecord(latest.payload));
  if (diff === undefined) {
    return undefined;
  }
  return {
    id: latest.id,
    kind: 'diff',
    title: 'Changes',
    status: 'done',
    diff,
  };
}

function shouldCollapse(previous: DerivingEntry, next: DerivingEntry): boolean {
  if (previous.activityKind !== 'tool.updated') {
    return false;
  }
  if (
    next.activityKind !== 'tool.updated' &&
    next.activityKind !== 'tool.completed'
  ) {
    return false;
  }
  return (
    previous.collapseKey !== undefined &&
    previous.collapseKey === next.collapseKey
  );
}

function mergeEntries(
  previous: WorkLogEntry,
  next: WorkLogEntry
): WorkLogEntry {
  return {
    ...previous,
    ...next,
    title: previous.title,
    detail: next.detail ?? previous.detail,
    diff: next.diff ?? previous.diff,
    output: next.output ?? previous.output,
  };
}

export function deriveWorkLogEntries(
  group: ReadonlyArray<OrchestrationThreadActivity>
): WorkLogEntry[] {
  const ordered = [...group].filter(isWorkToolActivity).sort(compareActivities);
  const collapsed: DerivingEntry[] = [];
  for (const activity of ordered) {
    const deriving = toDerivingEntry(activity);
    const previous = collapsed.at(-1);
    if (previous !== undefined && shouldCollapse(previous, deriving)) {
      collapsed[collapsed.length - 1] = {
        activityKind: deriving.activityKind,
        collapseKey: deriving.collapseKey ?? previous.collapseKey,
        entry: mergeEntries(previous.entry, deriving.entry),
      };
      continue;
    }
    collapsed.push(deriving);
  }
  const entries = collapsed.map((item) => item.entry);
  const diffEntry = deriveTurnDiffEntry(group);
  if (diffEntry === undefined) {
    return entries;
  }
  return [...entries, diffEntry];
}

/**
 * Present a work-log group: cap visible rows at `MAX_VISIBLE_WORK_LOG_ENTRIES`
 * and fold the overflow behind a `work-toggle` row with the hidden count.
 * `expandedGroupIds` (matched against the group's first entry id) reveals the
 * full group without a toggle.
 */
export function deriveThreadFeedPresentation(
  entries: ReadonlyArray<WorkLogEntry>,
  expandedGroupIds: ReadonlySet<string>
): ThreadFeedEntry[] {
  if (entries.length === 0) {
    return [];
  }
  const groupId = entries[0].id;
  const expanded = expandedGroupIds.has(groupId);
  const visible = expanded
    ? entries
    : entries.slice(-MAX_VISIBLE_WORK_LOG_ENTRIES);
  const result: ThreadFeedEntry[] = [];
  for (const entry of visible) {
    result.push({ kind: 'work-log', id: entry.id, entry });
  }
  // The toggle stays while expanded so the group can be folded again; its
  // count is what a collapse would hide, not what is hidden right now.
  const hiddenCount = entries.length - MAX_VISIBLE_WORK_LOG_ENTRIES;
  if (hiddenCount > 0) {
    result.push({
      kind: 'work-toggle',
      id: `work-toggle:${groupId}`,
      groupId,
      hiddenCount,
    });
  }
  return result;
}
