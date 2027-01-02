import { RcaUnavailable } from '../../domain/t3Mobile';
import { composerCatalog, composerFiles } from './composerDiscovery';
import { providerModels } from './providerModels';
import { Logger } from '@lib/logging';
import { z } from 'zod';
import { resumeCommand } from '../../domain/t3Mobile';
import type { T3Conversation, T3Snapshot } from '../../domain/t3Mobile';

export const threadSchema = z.object({
  id: z.string(),
  projectId: z.string(),
  worktreePath: z.string().nullish(),
  providerInstanceId: z.string().nullish(),
  modelSelection: z.object({
    instanceId: z.string(), model: z.string(),
    options: z.union([
      z.array(z.object({ id: z.string(), value: z.union([z.string(), z.boolean()]) })),
      z.record(z.string(), z.unknown()),
    ]).optional(),
  }).nullish().catch(null),
  runtimeMode: z.enum(['approval-required', 'auto-accept-edits', 'auto', 'full-access']).nullish(),
  title: z.string(),
});
const messageSchema = z.object({
  id: z.string(),
  role: z.enum(['user', 'assistant', 'system']),
  createdAt: z.string().optional(),
  runId: z.string().nullish(),
  text: z.string(),
  attachments: z
    .array(
      z.object({
        id: z.string(),
        type: z.enum(['image', 'file']),
        name: z.string(),
        mimeType: z.string(),
      })
    )
    .optional(),
});
function commandInput(input: unknown): unknown {
  if (typeof input !== 'string' || !input.trimStart().startsWith('{'))
    return input;
  try {
    return JSON.parse(input) as unknown;
  } catch {
    Logger.debug('coding_agent.t3.unstructured_tool_input');
    return input;
  }
}
const turnItemSchema = z.object({
  id: z.string(),
  type: z.string(),
  runId: z.string().nullish(),
  messageId: z.string().nullish(),
  name: z.string().nullish(),
  text: z.string().nullish(),
  input: z.unknown().transform(commandInput).optional(),
  output: z.unknown().optional(),
  status: z.string().optional(),
});
const runSchema = z.object({
  id: z.string(),
  status: z.string(),
  userMessageId: z.string().nullish(),
  queuePosition: z.number().nullish(),
  queueHeld: z.boolean().optional(),
});
const snapshotSchema = z.object({
  thread: threadSchema,
  messages: z.array(messageSchema),
  runs: z.array(runSchema).optional(),
  turnItems: z.array(turnItemSchema).optional(),
});
export const boundedSchema = z.object({
  snapshotSequence: z.number().int().nonnegative(),
  projection: snapshotSchema,
  rcaProjectRoot: z.string().optional(),
  rcaToolTextOffsets: z
    .record(z.string(), z.number().int().nonnegative())
    .optional(),
});

function upsert<T extends { id: string }>(items: T[], item: T): T[] {
  const index = items.findIndex((value) => value.id === item.id);
  if (index < 0) return [...items, item];
  const next = [...items];
  next[index] = item;
  return next;
}
const chunkSchema = z.object({
  kind: z.string(),
  snapshotSequence: z.number().optional(),
  projection: snapshotSchema.optional(),
  sequence: z.number().optional(),
  event: z.object({ type: z.string(), payload: z.unknown() }).optional(),
});
const envelopeSchema = z.object({
  _tag: z.string(),
  requestId: z.string().optional(),
  values: z.array(z.unknown()).optional(),
  exit: z
    .object({ _tag: z.string(), value: z.unknown().optional() })
    .optional(),
});

type SnapshotEvent = NonNullable<z.infer<typeof chunkSchema>['event']>;

/** The turn items with `row` in them. A tool seen for the first time is placed in the answer it interrupts, at the text written so far. */
function withTurnItem(snapshot: T3Snapshot, row: z.infer<typeof turnItemSchema>): T3Snapshot {
  const existing = snapshot.turnItems ?? [];
  let offsets = snapshot.toolTextOffsets;
  if (row.type === 'command_execution' && !existing.some((t) => t.id === row.id)) {
    const preceding = [...existing].reverse().find((t) => t.type === 'assistant_message' && t.runId === row.runId);
    offsets = { ...offsets, [row.id]: preceding?.text?.length ?? 0 };
  }
  return { ...snapshot, turnItems: upsert(existing, row), toolTextOffsets: offsets };
}

/** The snapshot after `event`, undefined for an event it does not follow. */
function afterEvent(snapshot: T3Snapshot, event: SnapshotEvent): T3Snapshot | undefined {
  switch (event.type) {
    case 'message.updated':
      return { ...snapshot, messages: upsert(snapshot.messages, messageSchema.parse(event.payload)) };
    case 'message.removed': {
      const { id } = z.object({ id: z.string() }).parse(event.payload);
      return {
        ...snapshot,
        messages: snapshot.messages.filter((message) => message.id !== id),
        turnItems: snapshot.turnItems?.filter((row) => row.messageId !== id),
      };
    }
    case 'run.created':
    case 'run.updated':
      return { ...snapshot, runs: upsert(snapshot.runs ?? [], runSchema.parse(event.payload)) };
    case 'turn-item.updated':
      return withTurnItem(snapshot, turnItemSchema.parse(event.payload));
    case 'thread.metadata-updated':
    case 'thread.model-selection-updated':
    case 'thread.runtime-mode-updated':
      return { ...snapshot, thread: threadSchema.parse(event.payload) };
  }
  return undefined;
}

export function openConversation(
  socket: WebSocket,
  base: string,
  threadId: string,
  update: (value: T3Snapshot) => void,
  disconnected: (error: Error) => void,
  initial?: z.infer<typeof boundedSchema>,
  projectRoot?: (id: string) => Promise<string>
): T3Conversation {
  let snapshot: T3Snapshot | undefined;
  let sequence = -1;
  let closed = false;
  let nextRequest = 1;
  const parts: string[] = [];
  const pending = new Map<
    string,
    { resolve(value: unknown): void; reject(reason: Error): void }
  >();

  function close(error?: Error) {
    if (closed) return;
    closed = true;
    socket.onopen = socket.onclose = socket.onerror = socket.onmessage = null;
    for (const request of pending.values())
      request.reject(error ?? new Error('Chat closed.'));
    pending.clear();
    parts.length = 0;
    socket.close();
    if (error) disconnected(error);
  }
  function request(id: string, tag: string, payload: unknown) {
    socket.send(
      JSON.stringify({ _tag: 'Request', id, tag, payload, headers: [] })
    );
  }
  function call(tag: string, payload: unknown): Promise<unknown> {
    if (closed || !snapshot)
      return Promise.reject(new Error('Waiting for the thread.'));
    const id = String(++nextRequest);
    return new Promise((resolve, reject) => {
      pending.set(id, { resolve, reject });
      try {
        request(id, tag, payload);
      } catch {
        Logger.warn('coding_agent.t3.rpc_send_failed');
        pending.delete(id);
        reject(new Error('Could not reach the chat server.'));
      }
    });
  }
  function apply(raw: unknown) {
    const item = chunkSchema.parse(raw);
    if (
      item.kind === 'snapshot' &&
      item.projection &&
      item.snapshotSequence !== undefined
    ) {
      sequence = item.snapshotSequence;
      snapshot = item.projection;
    } else if (
      item.kind === 'event' &&
      snapshot &&
      item.sequence !== undefined &&
      item.sequence > sequence
    ) {
      sequence = item.sequence;
      const next = item.event && afterEvent(snapshot, item.event);
      if (!next) return;
      snapshot = next;
    } else return;
    update(snapshot);
  }
  socket.onopen = () => {
    if (initial) {
      sequence = initial.snapshotSequence;
      snapshot = {
        ...initial.projection,
        toolTextOffsets: initial.rcaToolTextOffsets,
      };
      update(snapshot);
    }
    request(
      '1',
      'orchestration.subscribeThread',
      initial ? { threadId, afterSequence: sequence } : { threadId }
    );
  };
  socket.onerror = socket.onclose = () =>
    close(new RcaUnavailable());
  socket.onmessage = ({ data }) => {
    try {
      // Effect RPC may batch envelopes into a single message.
      let text = String(data);
      if (text.startsWith('\u001e')) {
        parts.push(text.slice(1));
        return;
      }
      if (parts.length) {
        text = parts.join('') + text;
        parts.length = 0;
      }
      const decoded: unknown = JSON.parse(text);
      for (const raw of Array.isArray(decoded) ? decoded : [decoded]) {
        const frame = envelopeSchema.parse(raw);
        if (frame._tag === 'Ping')
          socket.send(JSON.stringify({ _tag: 'Pong' }));
        if (frame._tag === 'Chunk' && frame.requestId === '1') {
          for (const value of frame.values ?? []) apply(value);
          socket.send(JSON.stringify({ _tag: 'Ack', requestId: '1' }));
        }
        if (frame._tag !== 'Exit' || !frame.requestId) continue;
        if (frame.requestId === '1') {
          close(new Error('The thread subscription ended.'));
          return;
        }
        const receipt = pending.get(frame.requestId);
        pending.delete(frame.requestId);
        if (frame.exit?._tag === 'Success') receipt?.resolve(frame.exit.value);
        else receipt?.reject(new Error('The server declined the request.'));
      }
    } catch {
      Logger.warn('coding_agent.t3.invalid_chat_update');
      close(new Error('The server returned an unreadable chat update.'));
    }
  };
  async function checkoutPath() {
    const thread = snapshot?.thread;
    if (thread?.worktreePath) return thread.worktreePath;
    if (initial?.rcaProjectRoot && thread?.projectId === initial.projection.thread.projectId) return initial.rcaProjectRoot;
    if (thread && projectRoot) return projectRoot(thread.projectId);
    throw new Error('Waiting for the workspace.');
  }
  return {
    close: () => close(),
    get commands() {
      const thread = snapshot?.thread;
      return thread?.modelSelection?.instanceId || thread?.providerInstanceId
        ? [
            { kind: 'command' as const, token: '/model', description: 'Choose the model' },
            { kind: 'command' as const, token: '/effort', description: 'Choose reasoning effort' },
            resumeCommand,
          ]
        : [];
    },
    async files(query) {
      return composerFiles(call, await checkoutPath(), query);
    },
    async listDirectory(path) {
      const cwd = await checkoutPath();
      return z.object({
        entries: z.array(z.object({ path: z.string(), kind: z.enum(['file', 'directory']) })),
        truncated: z.boolean(),
      }).parse(await call('projects.listEntries', { cwd, directoryPath: path }));
    },
    async readFile(path) {
      const cwd = await checkoutPath();
      return z.object({ contents: z.string(), truncated: z.boolean().default(false) })
        .parse(await call('projects.readFile', { cwd, relativePath: path }));
    },
    async catalog() {
      const provider = snapshot?.thread.modelSelection?.instanceId ?? snapshot?.thread.providerInstanceId;
      return provider ? composerCatalog(call, await checkoutPath(), provider) : [];
    },
    async models(instanceId) {
      return providerModels(await call('server.getConfig', {}), instanceId, snapshot?.thread.modelSelection);
    },
    async setModel(commandId, instanceId, model, option) {
      const selection = snapshot?.thread.modelSelection;
      if (option && (selection?.instanceId !== instanceId || selection.model !== model))
        throw new Error('The model changed. Reopen the effort picker.');
      const previous = selection?.options;
      const options = option && (previous && !Array.isArray(previous)
        ? { ...previous, [option.id]: option.value }
        : [...(previous ?? []).filter(row => row.id !== option.id), option]);
      await call('orchestration.dispatchCommand', {
        type: 'thread.model-selection.set', commandId, threadId, modelSelection: { instanceId, model, options },
      });
    },
    async setRuntimeMode(commandId, runtimeMode) {
      await call('orchestration.dispatchCommand', {
        type: 'thread.runtime-mode.set', commandId, threadId, runtimeMode,
      });
    },
    async openTab(tabId) {
      await call('mobile.session.openTab', { threadId, tabId });
    },
    async reorderQueuedRun(commandId, runId, beforeRunId) {
      await call('orchestration.dispatchCommand', {
        type: 'queued-run.reorder', commandId, threadId, runId, beforeRunId,
      });
    },
    async resumeQueue(commandId) {
      await call('orchestration.dispatchCommand', { type: 'queue.resume', commandId, threadId });
    },
    async send(commandId, text) {
      await call('orchestration.dispatchCommand', {
        type: 'message.dispatch',
        threadId,
        commandId,
        messageId: commandId,
        text,
        createdBy: 'user',
        creationSource: 'mobile',
        dispatchMode: { type: 'queue_after_active' },
      });
    },
    async resolveImage(attachment) {
      const asset = z
        .object({ relativeUrl: z.string(), expiresAt: z.number() })
        .parse(
          await call('assets.createUrl', {
            resource: {
              _tag: 'attachment',
              attachmentId: attachment.id,
              fileName: attachment.name,
              mimeType: attachment.mimeType,
              disposition: 'inline',
            },
          })
        );
      const url = new URL(asset.relativeUrl, base);
      if (url.origin !== new URL(base).origin)
        throw new Error('Unexpected image origin.');
      return { uri: url.href, expiresAt: asset.expiresAt };
    },
  };
}
