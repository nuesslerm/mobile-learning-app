import type {
  T3Attachment,
  T3Message,
  T3Snapshot,
  T3TurnItem,
} from './t3Mobile';

export type ToolGroup = {
  type: 'activity';
  key: string;
  tools: T3TurnItem[];
  images: T3Attachment[];
};

export type ChatRow =
  | { type: 'message'; key: string; message: T3Message; activity?: ToolGroup }
  | ToolGroup;

function readImage(tool: T3TurnItem, attachments: T3Attachment[]) {
  if (
    !['read', 'read_file', 'view_image'].includes(
      tool.name?.toLowerCase() ?? ''
    )
  )
    return;
  const input = tool.input;
  if (typeof input !== 'object' || !input) return;
  const files = input as Record<string, unknown>;
  const path = files.filePath ?? files.file_path ?? files.path;
  if (typeof path !== 'string') return;
  const name = path.split(/[\\/]/).pop();
  const matches = attachments.filter(
    (a) => a.type === 'image' && a.name === name
  );
  return matches.length === 1
    ? matches[0]
    : matches.find((a) => path.split(/[\\/]/).includes(a.id));
}

function itemsByRun(items: readonly T3TurnItem[]): Map<string, T3TurnItem[]> {
  const runs = new Map<string, T3TurnItem[]>();
  for (const item of items) {
    if (!item.runId) continue;
    const run = runs.get(item.runId);
    if (run) run.push(item);
    else runs.set(item.runId, [item]);
  }
  return runs;
}

/** The snapshot's messages with the longer text of the turn items, an answer the snapshot does not hold yet standing after its run's question. */
function currentMessages(snapshot: T3Snapshot): T3Message[] {
  const byId = new Map(snapshot.messages.map((m) => [m.id, m]));
  const pending = new Map<string | null | undefined, T3Message[]>();
  for (const item of snapshot.turnItems ?? []) {
    if (item.type !== 'assistant_message' || !item.messageId || !item.text)
      continue;
    const current = byId.get(item.messageId);
    if (current && current.text.length >= item.text.length) continue;
    const updated: T3Message = {
      ...current,
      id: item.messageId,
      runId: item.runId,
      role: 'assistant',
      text: item.text,
    };
    byId.set(updated.id, updated);
    if (!current) pending.set(item.runId, [...(pending.get(item.runId) ?? []), updated]);
  }
  const messages: T3Message[] = [];
  for (const message of snapshot.messages) {
    messages.push(byId.get(message.id) ?? message);
    const answers = message.role === 'user' && message.runId ? pending.get(message.runId) : undefined;
    if (!answers) continue;
    messages.push(...answers);
    pending.delete(message.runId);
  }
  return [...messages, ...[...pending.values()].flat()];
}

/** An answer's text cut where its tools ran, each run of tools hanging on the text before it. */
function withTools(
  message: T3Message,
  tools: readonly T3TurnItem[],
  images: readonly (T3Attachment | undefined)[],
  offsets: T3Snapshot['toolTextOffsets']
): ChatRow[] {
  const rows: ChatRow[] = [];
  const text = message.role === 'assistant' ? message.text : '';
  const pushText = (from: number, to: number) => {
    const row: ChatRow = { type: 'message', key: message.id + ':' + from, message: { ...message, text: text.slice(from, to) } };
    rows.push(row);
    return row;
  };
  let start = 0;
  let group: ToolGroup | undefined;
  for (const [index, tool] of tools.entries()) {
    const end = Math.max(start, Math.min(text.length, offsets?.[tool.id] ?? 0));
    const before = end > start ? pushText(start, end) : undefined;
    start = end;
    if (before || !group) {
      group = { type: 'activity', key: tool.id, tools: [], images: [] };
      if (before) before.activity = group;
      else rows.push(group);
    }
    group.tools.push(tool);
    const image = images[index];
    if (image && !group.images.some((a) => a.id === image.id))
      group.images.push(image);
  }
  if (start < text.length) pushText(start, text.length);
  return rows;
}

/** A question without the images its run went on to read: those show with the tool that read them. */
function questionRow(message: T3Message, images: readonly (T3Attachment | undefined)[]): ChatRow {
  const viewed = new Set(images.flatMap((a) => (a ? [a.id] : [])));
  return {
    type: 'message',
    key: message.id,
    message: { ...message, attachments: message.attachments?.filter((a) => !viewed.has(a.id)) },
  };
}

export function chatTranscript(snapshot: T3Snapshot): ChatRow[] {
  const rows: ChatRow[] = [];
  const runs = itemsByRun(snapshot.turnItems ?? []);
  const messages = currentMessages(snapshot);
  const attachmentsByRun = new Map(
    messages
      .filter((m) => m.role === 'user' && m.runId && m.attachments?.length)
      .map((m) => [m.runId, m.attachments!])
  );
  const answeredRuns = new Set(
    messages.filter((m) => m.role === 'assistant').map((m) => m.runId)
  );
  const shown = new Set<string>();
  for (const message of messages) {
    const { runId } = message;
    const answer = message.role === 'assistant';
    const tools = (runs.get(runId ?? '') ?? []).filter((t) => t.type === 'command_execution');
    const attachments = attachmentsByRun.get(runId) ?? [];
    const images = tools.map((t) => readImage(t, attachments));
    if (!answer) {
      rows.push(questionRow(message, images));
      if (!runId || answeredRuns.has(runId)) continue;
    }
    if (!runId || !tools.length || shown.has(runId)) {
      if (answer) rows.push({ type: 'message', key: message.id, message });
      continue;
    }
    shown.add(runId);
    rows.push(...withTools(message, tools, images, snapshot.toolTextOffsets));
  }
  return rows;
}
