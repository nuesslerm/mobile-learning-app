import { fileSystem } from './deviceModules';
import type { OpenProblems } from '../domain/ports';
import AsyncStorage from '@react-native-async-storage/async-storage';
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
      const { File } = await fileSystem();
      const bytes = await new File(uri).base64();
      const mime = bytes.startsWith('iVBOR') ? 'png' : bytes.startsWith('UklG') ? 'webp' : 'jpeg';
      return { ...source, image: 'data:image/' + mime + ';base64,' + bytes };
    })
  );
  return { ...input, sources };
}

function audioFormat(uri: string) {
  return /\.(wav|webm|mp3|ogg|flac|m4a)$/i.exec(uri)?.[1]?.toLowerCase() ?? 'm4a';
}

export const openProblems: OpenProblems = (pair, receive, warning, progress) => {
  const key = 'reader.outbox.v2.' + pair.scope;
  let live = true;
  let state: Snapshot | undefined;
  let queue: Submission[] = [];
  let socket: WebSocket | undefined;
  let attempt = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const files = new Map<number, { id: string; source: string }>();
  const cached = new Map<string, string>();
  function publish(value: Snapshot) {
    receive({
      ...value,
      answers: value.answers.map((a) => ({
        ...a,
        sources: a.sources.map((s) => ({ ...s, uri: cached.get(s.id) })),
      })),
    });
    for (const answer of value.answers) {
      if (answer.archived) continue;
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
  }
  async function saveImage(source: string, image: string) {
    const { File, Paths, Directory } = await fileSystem();
    if (!live || !state?.answers.some((a) => a.sources.some((s) => s.id === source))) return;
    if (!/^[a-zA-Z0-9_-]+$/.test(source) || !image.startsWith('data:image/'))
      throw new Error('Invalid screenshot');
    const folder = new Directory(Paths.document, 'reader', pair.scope);
    folder.create({ intermediates: true, idempotent: true });
    const file = new File(folder, source + '.jpg');
    if (!file.exists)
      await file.write(image.slice(image.indexOf(',') + 1), {
        encoding: 'base64',
      });
    cached.set(source, file.uri);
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
        const { File } = await fileSystem();
        progress?.('transcribing');
        const audio = await new File(recording.uri).base64();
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
  function connect() {
    if (!live) return;
    const NativeSocket = WebSocket as unknown as new (
      url: string,
      protocols: string[],
      options: { headers: Record<string, string> }
    ) => WebSocket;
    const current = new NativeSocket(pair.url.replace(/^http/, 'ws') + '/agent/v1/socket', [], {
      headers: { Authorization: 'Bearer ' + pair.token },
    });
    socket = current;
    let subscription: number;
    current.onopen = () => {
      subscription = send('problem.subscribe', {});
    };
    current.onmessage = ({ data }) => {
      if (!live || current !== socket) return;
      try {
        const frame = JSON.parse(String(data));
        if (frame.error) {
          warning(frame.error.message || 'RCA could not process this request.');
          if (frame.id === sending) {
            progress?.('retry');
            transcribing = false;
            sending = undefined;
          }
          if (frame.id === subscription) current.close();
          return;
        }
        const file = files.get(frame.id);
        if (file) {
          void saveImage(file.source, frame.result)
            .catch((error) => Logger.withError(error).warn('reader.source_failed'))
            .finally(() => files.delete(frame.id));
          return;
        }
        if (frame.id === subscription) {
          state = snapshot.parse(frame.result);
          attempt = 0;
          publish(state);
          if (selected) {
            send('problem.select', { id: selected });
            selected = undefined;
          }
          void drain();
        } else if (frame.id !== undefined && frame.id === sending) {
          if (transcribing) {
            const uri = queue[0].sources.find((s) => s.kind === 'speech')?.uri;
            const text = frame.result?.text;
            transcribing = false;
            sending = undefined;
            if (typeof text !== 'string' || !text.trim()) {
              progress?.();
              warning('No speech detected. Record a new question.');
              const silent = queue[0];
              queue = queue
                .slice(1)
                .map((item) =>
                  item.parent === silent.id ? { ...item, parent: silent.parent, mode: silent.mode } : item
                );
            } else {
              queue = [
                {
                  ...queue[0],
                  sources: queue[0].sources.map((source) =>
                    source.kind === 'speech'
                      ? {
                          id: source.id,
                          kind: source.kind,
                          at: source.at,
                          text: text.trim(),
                        }
                      : source
                  ),
                },
                ...queue.slice(1),
              ];
            }
            void serialize(key, persist)
              .then(async () => {
                void drain();
                if (uri) {
                  const { File } = await fileSystem();
                  const file = new File(uri);
                  if (file.exists) file.delete();
                }
              })
              .catch((error) => Logger.withError(error).warn('reader.transcript_failed'));
            return;
          }
          const submitted = queue[0];
          queue = queue
            .slice(1)
            .map((item) =>
              item.parent === submitted.id && frame.result.id !== submitted.id
                ? { ...item, parent: frame.result.id }
                : item
            );
          sending = undefined;
          progress?.();
          void serialize(key, persist)
            .then(drain)
            .catch((error) => {
              Logger.withError(error).warn('reader.ack_failed');
            });
        } else if (frame.event?.type?.startsWith('problem.') && state) {
          state = applyEvent(state, frame.event);
          publish(state);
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
          const { File, Paths, Directory } = await fileSystem();
          const folder = new Directory(Paths.document, 'reader', pair.scope);
          folder.create({ intermediates: true, idempotent: true });
          const target = new File(folder, recording.id + '.' + audioFormat(recording.uri));
          await new File(recording.uri).move(target);
          input = {
            ...input,
            sources: input.sources.map((s) => (s === recording ? { ...s, uri: target.uri } : s)),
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
        selected = undefined;
      }
    },
    retry(id) {
      if (state) send('problem.retry', { id });
      else warning('Reconnect to retry.');
    },
  };
};
