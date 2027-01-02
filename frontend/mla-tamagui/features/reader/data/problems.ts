import { audioFormat, cacheImage, discard, readBytes, saveMedia } from './media';
import { readerSocket } from './socket';
import type { Deployment, OpenProblems } from '../domain/ports';
import AsyncStorage from '@react-native-async-storage/async-storage';
import { tracedFetchInternal } from '@lib/tracing';
import { Logger } from '@lib/logging';
import { applyEvent, snapshot, type Submission, type Snapshot } from '../domain/problems';

const writes = new Map<string, Promise<void>>();
function serialize(key: string, save: () => Promise<void>) {
  const write = (writes.get(key) ?? Promise.resolve()).then(save);
  writes.set(
    key,
    write.catch((error) => {
      Logger.withError(error).warn('reader.queue_write_failed');
    })
  );
  return write;
}

async function prepare(input: Submission) {
  const sources = await Promise.all(
    input.sources.map(async ({ uri, ...source }) => {
      if (source.kind === 'speech' || !uri) return source;
      const bytes = await readBytes(uri);
      const mime = bytes.startsWith('iVBOR') ? 'png' : bytes.startsWith('UklG') ? 'webp' : 'jpeg';
      return { ...source, image: 'data:image/' + mime + ';base64,' + bytes };
    })
  );
  return { ...input, sources };
}

async function serverVersion(url: string): Promise<Deployment | undefined> {
  try {
    const response = await tracedFetchInternal(url + '/health', { method: 'GET' });
    if (!response.ok) return undefined;
    const { commit, reader } = await response.json();
    const version = /^[a-f0-9]{7,40}$/.test(commit) ? commit.slice(0, 9) : 'unversioned';
    const field = (value: unknown) => typeof value === 'string' && value.trim() ? value.trim() : undefined;
    return {
      version,
      model: field(reader?.model),
      effort: field(reader?.effort),
      provider: field(reader?.provider),
      answerMode: field(reader?.answerMode),
      deadlineSeconds: Number.isFinite(reader?.deadlineSeconds) ? reader.deadlineSeconds : undefined,
      fallback: reader?.fallback === null ? null : field(reader?.fallback),
    };
  } catch (error) {
    Logger.withError(error).warn('reader.version_unavailable');
    return undefined;
  }
}

export const openProblems: OpenProblems = (pair, receive, warning, progress, offline, deployment) => {
  const key = 'reader.outbox.v2.' + pair.scope;
  let live = true;
  let state: Snapshot | undefined;
  let queue: Submission[] = [];
  let socket: WebSocket | undefined;
  let attempt = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const files = new Map<number, { id: string; source: string }>();
  const cached = new Map<string, string>();
  function publish(value: Snapshot, deltaId?: string) {
    // A delta changes only text. Source hydration and attachment requests happen on snapshots.
    if (deltaId) {
      receive(value, deltaId);
      return;
    }
    const visible = receive({
      ...value,
      answers: value.answers.map((a) => ({
        ...a,
        sources: a.sources.map((s) => ({ ...s, uri: cached.get(s.id) })),
      })),
    });
    requestImages(value, visible ?? value.selected);
  }
  function requestImages(value: Snapshot, id: string | null) {
    const answer = value.answers.find((a) => a.id === id);
    if (!answer || answer.archived) return;
    for (const source of answer.sources) {
      if (
        source.kind !== 'image' ||
        cached.has(source.id) ||
        Array.from(files.values()).some((f) => f.source === source.id)
      )
        continue;
      const params = { id: answer.id, source: source.id };
      files.set(send('problem.source', params), params);
    }
  }
  async function saveImage(source: string, image: string) {
    if (!live || !state?.answers.some((a) => a.sources.some((s) => s.id === source))) return;
    if (!/^[a-zA-Z0-9_-]+$/.test(source) || !image.startsWith('data:image/'))
      throw new Error('Invalid screenshot');
    const uri = await cacheImage(pair.scope, source, image);
    if (!live || !state) return;
    cached.set(source, uri);
    publish(state);
  }
  let request = 0;
  let sending: number | undefined;
  let transcribing = false;
  let selected: string | undefined;
  const loaded = (writes.get(key) ?? Promise.resolve())
    .then(() => AsyncStorage.getItem(key))
    .then((value) => {
      if (value) queue = JSON.parse(value) as Submission[];
    });
  function persist() {
    return AsyncStorage.setItem(key, JSON.stringify(queue));
  }
  function send(method: string, params: unknown) {
    const id = ++request;
    socket?.send(JSON.stringify({ id, method, params }));
    return id;
  }
  async function drain() {
    if (!live || !state || sending !== undefined || !queue.length) return;
    const current = socket;
    const item = queue[0];
    sending = -1;
    try {
      const recording = item.sources.find((source) => source.kind === 'speech' && source.uri);
      if (recording?.uri) {
        progress?.('transcribing');
        const audio = await readBytes(recording.uri);
        if (live && state && current === socket) {
          transcribing = true;
          sending = send('speech.transcribe', { audio, format: audioFormat(recording.uri) });
        }
        return;
      }
      progress?.('sending');
      const prepared = await prepare(item);
      if (live && current === socket && state) sending = send('problem.capture', prepared);
    } catch (error) {
      Logger.withError(error).warn('reader.outbox_failed');
      sending = undefined;
      progress?.('retry');
      warning('Could not send this capture. It remains on this device.');
    }
  }
  function saveQueue(failure: string, then: () => void | Promise<void>) {
    void serialize(key, persist)
      .then(then)
      .catch((error) => Logger.withError(error).warn(failure));
  }
  function transcribed(text: unknown) {
    const [recorded, ...later] = queue;
    const uri = recorded.sources.find((s) => s.kind === 'speech')?.uri;
    transcribing = false;
    sending = undefined;
    if (typeof text !== 'string' || !text.trim()) {
      progress?.();
      warning('No speech detected. Record a new question.');
      queue = later.map((item) =>
        item.parent === recorded.id ? { ...item, parent: recorded.parent, mode: recorded.mode } : item
      );
    } else {
      const sources = recorded.sources.map((source) =>
        source.kind === 'speech'
          ? { id: source.id, kind: source.kind, at: source.at, text: text.trim() }
          : source
      );
      queue = [{ ...recorded, sources }, ...later];
    }
    saveQueue('reader.transcript_failed', async () => {
      void drain();
      if (uri) await discard(uri);
    });
  }
  function submitted(id: string) {
    const [sent, ...later] = queue;
    queue = later.map((item) => (item.parent === sent.id && id !== sent.id ? { ...item, parent: id } : item));
    sending = undefined;
    progress?.();
    saveQueue('reader.ack_failed', drain);
  }
  function subscribed(value: unknown) {
    state = snapshot.parse(value);
    attempt = 0;
    publish(state);
    if (selected) {
      send('problem.select', { id: selected });
      requestImages(state, selected);
      selected = undefined;
    }
    void drain();
  }
  function refused(id: number, message: string | undefined) {
    files.delete(id);
    warning(message || 'RCA could not process this request.');
    if (id !== sending) return;
    progress?.('retry');
    transcribing = false;
    sending = undefined;
  }
  function received(frame: { id: number; result: string }, file: { source: string }) {
    void saveImage(file.source, frame.result)
      .catch((error) => Logger.withError(error).warn('reader.source_failed'))
      .finally(() => files.delete(frame.id));
  }
  function connect() {
    if (!live) return;
    const current = readerSocket(pair);
    socket = current;
    let subscription: number;
    current.onopen = () => {
      subscription = send('problem.subscribe', {});
      if (deployment) {
        void serverVersion(pair.url).then((data) => {
          if (live && current === socket && current.readyState === 1) deployment(data);
        });
      }
    };
    current.onmessage = ({ data }) => {
      if (!live || current !== socket) return;
      try {
        const frame = JSON.parse(String(data));
        if (frame.error) {
          refused(frame.id, frame.error.message);
          if (frame.id === subscription) current.close();
          return;
        }
        const file = files.get(frame.id);
        if (file) received(frame, file);
        else if (frame.id === subscription) subscribed(frame.result);
        else if (frame.id !== undefined && frame.id === sending) {
          if (transcribing) transcribed(frame.result?.text);
          else submitted(frame.result.id);
        } else if (frame.event?.type?.startsWith('problem.') && state) {
          const nextState = applyEvent(state, frame.event);
          if (state === nextState) return;
          state = nextState;
          publish(state, frame.event.type === 'problem.delta' ? frame.event.id : undefined);
        }
      } catch (error) {
        Logger.withError(error).warn('reader.invalid_stream');
        current.close();
      }
    };
    current.onerror = () => current.close();
    current.onclose = () => {
      if (!live || socket !== current) return;
      files.clear();
      offline?.();
      if (queue.length) progress?.('offline');
      transcribing = false;
      state = undefined;
      sending = undefined;
      timer = setTimeout(connect, Math.min(15000, 500 * 2 ** attempt++));
    };
  }
  void loaded.then(connect).catch((error) => {
    Logger.withError(error).warn('reader.outbox_restore_failed');
    warning('Could not restore captures.');
  });
  return {
    close() {
      live = false;
      clearTimeout(timer);
      socket?.close();
    },
    retryDelivery() {
      void drain();
    },
    async submit(input) {
      if (!queue.length) progress?.('saving');
      // Reserve the capture's place before moving audio so later submissions and a reopened feed wait for it.
      await serialize(key, async () => {
        await loaded;
        if (queue.some((item) => item.id === input.id)) return;
        const recording = input.sources.find((source) => source.kind === 'speech');
        if (recording?.uri) {
          const uri = await saveMedia(pair.scope, recording.id + '.' + audioFormat(recording.uri), recording.uri, true);
          input = {
            ...input,
            sources: input.sources.map((s) => (s === recording ? { ...s, uri } : s)),
          };
        }
        queue = [...queue, input];
        await persist();
      });
      if (!live) return;
      if (!state) progress?.('offline');
      await drain();
    },
    select(id) {
      selected = id;
      if (state) {
        send('problem.select', { id });
        requestImages(state, id);
        selected = undefined;
      }
    },
    retry(id) {
      if (state) send('problem.retry', { id });
      else warning('Reconnect to retry.');
    },
  };
};
