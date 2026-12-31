// features/coding-agent/src/domain/toolPayload.ts
//
// Pure, total sniffer for an `OrchestrationThreadActivity.payload` record:
// returns the canonical `{kind, title, detail?, command?, path?, url?,
// diff?, output?}` shape used by `workLog.ts` (to label a work-log row) and
// `pendingRequests.ts` (to label an open approval). Ported from the sniffing
// helpers around `references/t3code/apps/mobile/src/lib/threadActivity.ts`
// ~347-440 onto our `OrchestrationThread` shapes: no `effect`, no IO.

export type ToolPayloadKind =
  | 'command'
  | 'file_change'
  | 'file_read'
  | 'web_search'
  | 'mcp'
  | 'tool';

export interface ToolPayload {
  kind: ToolPayloadKind;
  title: string;
  detail?: string;
  command?: string;
  path?: string;
  url?: string;
  diff?: string;
  output?: string;
}

export interface McpIdentity {
  server: string;
  tool: string;
}

/** What a payload says, before it is shaped for one of its readers. */
export interface PayloadFacts {
  kind: ToolPayloadKind;
  title: string | null;
  command: string | null;
  files: readonly string[];
  mcp: McpIdentity | null;
  url: string | null;
  detail: string | undefined;
  diff: string | undefined;
  output: string | undefined;
}

export function asRecord(value: unknown): Record<string, unknown> | null {
  return value !== null && typeof value === 'object'
    ? (value as Record<string, unknown>)
    : null;
}

export function asTrimmedString(value: unknown): string | null {
  if (typeof value !== 'string') {
    return null;
  }
  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : null;
}

function formatCommandValue(value: unknown): string | null {
  const direct = asTrimmedString(value);
  if (direct !== null) {
    return direct;
  }
  if (!Array.isArray(value)) {
    return null;
  }
  const parts: string[] = [];
  for (const entry of value) {
    const part = asTrimmedString(entry);
    if (part !== null) {
      parts.push(part);
    }
  }
  return parts.length > 0 ? parts.join(' ') : null;
}

function firstText(candidates: readonly unknown[]): string | null {
  for (const candidate of candidates) {
    const text = asTrimmedString(candidate);
    if (text !== null) {
      return text;
    }
  }
  return null;
}

function stripTrailingExitCode(value: string): string {
  return value.replace(/<exited with exit code \d+>\s*$/i, '').trim();
}

function extractCommand(
  payload: Record<string, unknown> | null
): string | null {
  const data = asRecord(payload?.data);
  const item = asRecord(data?.item);
  const candidates: unknown[] = [
    item?.command,
    asRecord(item?.input)?.command,
    asRecord(item?.result)?.command,
    asRecord(data?.input)?.command,
    data?.command,
    payload?.command,
    payload?.itemType === 'command_execution' &&
    typeof payload.detail === 'string'
      ? stripTrailingExitCode(payload.detail)
      : null,
  ];
  for (const candidate of candidates) {
    const command = formatCommandValue(candidate);
    if (command !== null) {
      return command;
    }
  }
  return null;
}

function extractChangedFiles(
  payload: Record<string, unknown> | null
): string[] {
  const data = asRecord(payload?.data);
  const direct = Array.isArray(data?.changedFiles)
    ? data?.changedFiles
    : payload?.changedFiles;
  if (Array.isArray(direct)) {
    const files: string[] = [];
    for (const entry of direct) {
      const file = asTrimmedString(entry);
      if (file !== null) {
        files.push(file);
      }
    }
    return files;
  }
  const files: string[] = [];
  const seen = new Set<string>();
  const collect = (value: unknown, depth: number): void => {
    if (depth > 3 || files.length >= 12) {
      return;
    }
    if (Array.isArray(value)) {
      for (const entry of value) {
        collect(entry, depth + 1);
        if (files.length >= 12) {
          return;
        }
      }
      return;
    }
    const record = asRecord(value);
    if (record === null) {
      return;
    }
    for (const key of [
      'path',
      'filePath',
      'relativePath',
      'filename',
      'newPath',
      'oldPath',
    ]) {
      const file = asTrimmedString(record[key]);
      if (file !== null && !seen.has(file)) {
        seen.add(file);
        files.push(file);
      }
    }
    for (const key of [
      'item',
      'result',
      'input',
      'changes',
      'files',
      'edits',
      'patch',
      'operations',
    ]) {
      if (key in record) {
        collect(record[key], depth + 1);
      }
    }
  };
  collect(data, 0);
  return files;
}

function sniffMcpIdentity(
  payload: Record<string, unknown> | null
): McpIdentity | null {
  const data = asRecord(payload?.data);
  const item = asRecord(data?.item);
  const server = firstText([item?.server, data?.serverName, data?.mcpServerId, data?.server]);
  const tool = firstText([item?.tool, item?.toolName, data?.toolName, data?.name]);
  if (server === null && tool === null) {
    return null;
  }
  return { server: server ?? '', tool: tool ?? '' };
}

function sniffUrl(payload: Record<string, unknown> | null): string | null {
  const data = asRecord(payload?.data);
  const item = asRecord(data?.item);
  return firstText([item?.url, data?.url, payload?.url]);
}

function sniffToolPayloadKind(
  payload: Record<string, unknown> | null,
  command: string | null,
  files: readonly string[],
  mcp: McpIdentity | null,
  url: string | null
): ToolPayloadKind {
  const itemType = asTrimmedString(payload?.itemType);
  if (itemType === 'file_read') {
    return 'file_read';
  }
  if (itemType === 'mcp_tool_call' || mcp !== null) {
    return 'mcp';
  }
  if (itemType === 'web_search' || url !== null) {
    return 'web_search';
  }
  if (itemType === 'command_execution' || command !== null) {
    return 'command';
  }
  if (itemType === 'file_change' || files.length > 0) {
    return 'file_change';
  }
  return 'tool';
}

function mcpName(mcp: McpIdentity): string {
  return [mcp.server, mcp.tool].filter((part) => part.length > 0).join('.');
}

function sniffDetail(
  kind: ToolPayloadKind,
  payload: Record<string, unknown> | null,
  command: string | null,
  files: readonly string[],
  mcp: McpIdentity | null,
  url: string | null
): string | undefined {
  if (kind === 'command' && command !== null) {
    return command;
  }
  if (kind === 'file_change' || kind === 'file_read') {
    if (files.length > 0) {
      return files.join(', ');
    }
  }
  if (kind === 'web_search') {
    const query =
      asTrimmedString(asRecord(payload?.data)?.query) ??
      asTrimmedString(payload?.detail);
    return url ?? query ?? undefined;
  }
  if (kind === 'mcp' && mcp !== null) {
    return mcpName(mcp);
  }
  return asTrimmedString(payload?.detail) ?? undefined;
}

function sniffOutput(payload: Record<string, unknown> | null): string | undefined {
  const data = asRecord(payload?.data);
  const item = asRecord(data?.item);
  const result = asRecord(item?.result);
  return firstText([data?.output, item?.output, item?.aggregatedOutput, result?.output, payload?.output]) ?? undefined;
}

function sniffDiff(payload: Record<string, unknown> | null): string | undefined {
  const data = asRecord(payload?.data);
  const patch =
    typeof data?.patch === 'string'
      ? data.patch
      : typeof payload?.patch === 'string'
        ? payload.patch
        : undefined;
  if (patch !== undefined && patch.trim().length > 0) {
    return patch;
  }
  return undefined;
}

export function readPayload(payload: unknown): PayloadFacts {
  const record = asRecord(payload);
  const command = extractCommand(record);
  const files = extractChangedFiles(record);
  const mcp = sniffMcpIdentity(record);
  const url = sniffUrl(record);
  const kind = sniffToolPayloadKind(record, command, files, mcp, url);
  return {
    kind,
    title: asTrimmedString(record?.title),
    command,
    files,
    mcp,
    url,
    detail: sniffDetail(kind, record, command, files, mcp, url),
    diff: sniffDiff(record),
    output: sniffOutput(record),
  };
}

/**
 * Sniff a tool-payload record into the canonical `{kind, title, detail?,
 * command?, path?, url?, diff?, output?}` shape. `fallbackTitle` is used when
 * the payload carries no explicit title (typical: the activity's `summary`).
 */
export function sniffToolPayload(
  payload: unknown,
  fallbackTitle = ''
): ToolPayload {
  const { kind, title, command, files, mcp, url, detail, diff, output } = readPayload(payload);
  const result: ToolPayload = { kind, title: title ?? fallbackTitle };
  if (detail !== undefined) result.detail = detail;
  if (kind === 'command' && command !== null) result.command = command;
  if (
    (kind === 'file_change' || kind === 'file_read') &&
    files.length > 0
  ) {
    result.path = files[0];
  }
  if (kind === 'web_search' && url !== null) result.url = url;
  if (kind === 'mcp' && mcp !== null) result.command = mcpName(mcp);
  if (diff !== undefined) result.diff = diff;
  if (output !== undefined) result.output = output;
  return result;
}
