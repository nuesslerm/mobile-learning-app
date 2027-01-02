import { afterEach, expect, it, vi } from 'vitest';
import { openProblems } from '../problems';

const disk = vi.hoisted(() => ({
  values: new Map<string, string>(),
  move: vi.fn(async () => {}),
  remove: vi.fn(),
}));

vi.mock('@react-native-async-storage/async-storage', () => ({
  default: {
    getItem: async (key: string) => disk.values.get(key) ?? null,
    setItem: async (key: string, value: string) => {
      disk.values.set(key, value);
    },
  },
}));

vi.mock('../deviceModules', () => ({
  fileSystem: async () => ({
    Paths: { document: 'private' },
    Directory: class {
      create() {}
    },
    File: class {
      uri = 'private/voice.m4a';
      exists = true;
      move = disk.move;
      delete = disk.remove;
      async base64() {
        return 'AQID';
      }
    },
  }),
}));

class Socket {
  static opened: Socket[] = [];
  requests: { id: number; method: string; params: unknown }[] = [];
  onopen?: () => void;
  onmessage?: (event: { data: string }) => void;
  onclose?: () => void;
  constructor() {
    Socket.opened.push(this);
  }
  send(data: string) {
    this.requests.push(JSON.parse(data));
  }
  close() {
    this.onclose?.();
  }
  reply(index: number, result: unknown) {
    this.onmessage?.({ data: JSON.stringify({ id: this.requests[index].id, result }) });
  }
}

function open(progress = vi.fn()) {
  vi.stubGlobal('WebSocket', Socket);
  return openProblems({ url: 'https://reader.test', token: 'test', scope: 'device' }, vi.fn(), vi.fn(), progress);
}

async function connect(index: number) {
  await vi.waitFor(() => expect(Socket.opened[index]).toBeDefined());
  const socket = Socket.opened[index];
  socket.onopen?.();
  expect(socket.requests[0].method).toBe('problem.subscribe');
  socket.reply(0, { seq: 1, selected: 'other', answers: [] });
  return socket;
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
  disk.values.clear();
  Socket.opened = [];
});

it('Given an interrupted audio upload, when retrying, then the saved recording and original destination survive until transcription', async () => {
  const progress = vi.fn();
  const feed = open(progress);
  const socket = await connect(0);
  await feed.submit({
    id: 'spoken',
    parent: 'q1',
    mode: 'fork',
    sources: [{ id: 'voice', kind: 'speech', at: 1, uri: 'cache/voice.m4a', text: 'Voice question' }],
  });
  const upload = socket.requests[1];
  expect(upload).toMatchObject({ method: 'speech.transcribe', params: { audio: 'AQID', format: 'm4a' } });
  socket.onmessage?.({ data: JSON.stringify({ id: upload.id, error: { message: 'Interrupted' } }) });
  expect(progress).toHaveBeenLastCalledWith('retry');
  expect(disk.remove).not.toHaveBeenCalled();
  feed.retryDelivery?.();
  await vi.waitFor(() => expect(socket.requests[2]).toMatchObject({ method: upload.method, params: upload.params }));
  socket.reply(2, { text: 'Why BFS?' });
  await vi.waitFor(() => expect(socket.requests[3]).toMatchObject({
    method: 'problem.capture',
    params: { id: 'spoken', parent: 'q1', mode: 'fork', sources: [{ id: 'voice', text: 'Why BFS?' }] },
  }));
  socket.reply(3, { id: 'spoken' });
  expect(disk.remove).toHaveBeenCalledOnce();
  feed.close();
});

it.each(['online', 'reopened'])(
  'Given a pending voice save, when a screenshot arrives, then the %s reader sends both in order on their original paths',
  async (scenario) => {
    let release = () => {};
    const wait = new Promise<void>((resolve) => {
      release = resolve;
    });
    disk.move.mockReturnValueOnce(wait);
    const first = open();
    const original = scenario === 'online' ? await connect(0) : undefined;
    const voice = first.submit({
      id: 'spoken',
      parent: 'q1',
      mode: 'fork',
      sources: [{ id: 'voice', kind: 'speech', at: 1, uri: 'cache/voice.m4a', text: 'Voice question' }],
    });
    await vi.waitFor(() => expect(disk.move).toHaveBeenCalledOnce());
    const screenshot = first.submit({
      id: 'later',
      parent: 'q2',
      mode: 'revise',
      sources: [{ id: 'image', kind: 'image', at: 2, uri: 'photo.jpg', text: 'New constraint' }],
    });
    if (!original) first.close();
    const next = original ? first : open();
    release();
    await Promise.all([voice, screenshot]);
    const socket = original ?? (await connect(1));
    await vi.waitFor(() => expect(socket.requests[1]?.method).toBe('speech.transcribe'));
    socket.reply(1, { text: ' Why BFS? ' });
    await vi.waitFor(() =>
      expect(socket.requests[2]?.params).toEqual({
        id: 'spoken',
        parent: 'q1',
        mode: 'fork',
        sources: [{ id: 'voice', kind: 'speech', at: 1, text: 'Why BFS?' }],
      })
    );
    expect(disk.remove).toHaveBeenCalledOnce();
    next.close();
    const replay = open();
    const retry = await connect(original ? 1 : 2);
    await vi.waitFor(() => expect(retry.requests[1]?.params).toEqual(socket.requests[2].params));
    expect(retry.requests[1].method).toBe('problem.capture');
    retry.reply(1, { id: 'spoken' });
    await vi.waitFor(() =>
      expect(retry.requests[2]).toMatchObject({
        method: 'problem.capture',
        params: { id: 'later', parent: 'q2', mode: 'revise' },
      })
    );
    retry.reply(2, { id: 'later' });
    replay.close();
    const restored = open();
    const last = await connect(original ? 2 : 3);
    expect(last.requests.map(({ method }) => method)).toEqual(['problem.subscribe']);
    restored.close();
  }
);

it('Given a large history, when opening Reader and revisiting an answer, then only the visible screenshots are requested', async () => {
  vi.stubGlobal('WebSocket', Socket);
  const answers = Array.from({ length: 225 }, (_, index) => {
    const id = String(index);
    return {
      id, thread: id, question: id, problem: id, parent: null, previous: null, level: 1,
      generation: 1, status: 'complete', text: '', read: true, archived: false,
      sources: [{ id, kind: 'image', at: index, text: '' }],
    };
  });
  let visible = '14';
  const feed = openProblems({ url: 'https://reader.test', token: 'test', scope: 'device' }, () => visible, vi.fn());
  await vi.waitFor(() => expect(Socket.opened[0]).toBeDefined());
  const socket = Socket.opened[0];
  socket.onopen?.();
  socket.reply(0, { seq: 1, selected: '224', answers });
  const images = () => socket.requests.filter((r) => r.method === 'problem.source').map((r) => r.params);
  expect(images()).toHaveLength(1);
  expect(images()).toEqual([{ id: '14', source: '14' }]);
  visible = '3';
  feed.select(visible);
  expect(images().at(-1)).toEqual({ id: '3', source: '3' });
  feed.select('14');
  expect(images()).toHaveLength(2);
  feed.close();
});
