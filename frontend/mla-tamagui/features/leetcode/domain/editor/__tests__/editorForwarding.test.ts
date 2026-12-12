import { createDeferredEngine, createEditorClient, type EditorClient } from '@lib/code-editor-api';
import { createFakeEditor } from '@lib/code-editor-api/testing';
import { waitUntil } from '@lib/waits';
import { describe, expect, it } from 'vitest';

import type { ToEditorMessage } from '../../ports';
import { createForwardingPost, everyMessageIsListed, FORWARDED_TYPES, LEGACY_TYPES } from '../editorForwarding';

// one sample of every message: a new ToEditorMessage type fails to compile here until it is given a sample
const SAMPLES: { [K in ToEditorMessage['type']]: Extract<ToEditorMessage, { type: K }> } = {
  init: { type: 'init', config: { initialText: '', isDark: false, fontSize: 14, lineHeight: 20, wordWrap: false, language: 'python', cursorColor: '#000', selectionColor: '#ccc', backgroundColor: '#fff', gutterColor: '#eee', borderColor: '#ddd', tabSize: 4, noAutoFocus: false } },
  updateConfig: { type: 'updateConfig', config: { wordWrap: true } },
  focus: { type: 'focus' },
  setSelection: { type: 'setSelection', start: 0, end: 0 },
  insertAt: { type: 'insertAt', text: 'x' },
  typeText: { type: 'typeText', text: 'x' },
  undo: { type: 'undo' },
  redo: { type: 'redo' },
  blur: { type: 'blur' },
};

function setup() {
  const fake = createFakeEditor({ text: 'abc' });
  const client = createEditorClient(fake.engine);
  const legacy: ToEditorMessage[] = [];
  return { fake, client, legacy, post: createForwardingPost(client, (msg) => legacy.push(msg)) };
}
// a later call through the same client answers after every call posted before it: the forwarded calls have landed
const settled = (client: EditorClient) => client.hello().then(() => undefined, () => undefined);

describe('the editor port forwarding', () => {
  it('given every message type, when each is listed, then it is forwarded or still legacy and never both', () => {
    expect(everyMessageIsListed).toBe(true);
    const listed = [...FORWARDED_TYPES, ...LEGACY_TYPES];
    expect(new Set(listed).size).toBe(listed.length);
    expect([...listed].sort()).toEqual(Object.keys(SAMPLES).sort());
  });

  it.each(LEGACY_TYPES)('given a %s message, when it is posted, then it takes the old script path and the engine is untouched', async (type) => {
    // Given an editor and a forwarding port
    const { fake, client, legacy, post } = setup();

    // When a legacy message is posted
    post(SAMPLES[type]);
    await settled(client);

    // Then it went to the old path and the editor did not change
    expect(legacy).toEqual([SAMPLES[type]]);
    expect(fake.peek().revision).toBe(0);
  });

  it('given an edit, when undo and redo are posted, then they run as typed calls and nothing goes to the old path', async () => {
    // Given an edit made through the API
    const { fake, client, legacy, post } = setup();
    await client.insertAt(0, 'Z');

    // When undo and then redo are posted
    post(SAMPLES.undo);
    await settled(client);
    expect(fake.text()).toBe('abc');
    post(SAMPLES.redo);
    await settled(client);

    // Then the text came back and the old path saw nothing
    expect(fake.text()).toBe('Zabc');
    expect(legacy).toEqual([]);
  });

  it('given a focus message, when it is posted, then the editor reports focused and the old path saw nothing', async () => {
    // Given a blurred editor and a forwarding port
    const { fake, client, legacy, post } = setup();
    expect(fake.peek().focused).toBe(false);

    // When focus is posted
    post(SAMPLES.focus);
    await settled(client);

    // Then the typed call focused it and nothing went to the old path
    expect(fake.peek().focused).toBe(true);
    expect(legacy).toEqual([]);
  });

  it('given a focused editor, when blur is posted, then the editor lets go through the api and the old path saw nothing', async () => {
    const { fake, client, legacy, post } = setup();
    await client.focus();
    expect(fake.peek().focused).toBe(true);

    post(SAMPLES.blur);
    await settled(client);

    expect(fake.peek().focused).toBe(false);
    expect(legacy).toEqual([]);
  });

  it('given iOS, when blur is posted, then the page\'s own script gets it and the api is not asked', async () => {
    // Given a forwarder told that blur is not proven through the api on this platform
    const fake = createFakeEditor({ text: 'abc' });
    const client = createEditorClient(fake.engine);
    await client.focus();
    const legacy: ToEditorMessage[] = [];
    const post = createForwardingPost(client, (msg) => legacy.push(msg), { blurThroughApi: false });

    // When blur is posted
    post(SAMPLES.blur);
    await settled(client);

    // Then the script has it and the editor is still focused, because only the script's own handler lets go
    expect(legacy).toEqual([SAMPLES.blur]);
    expect(fake.peek().focused).toBe(true);
  });

  it('given a setSelection message, when it is posted, then the typed select lands, the editor is focused and the old path saw nothing', async () => {
    const { fake, legacy, post } = setup();

    post({ type: 'setSelection', start: 1, end: 2 });
    // the select and then the focus: the focus is the last of the two to land
    await waitUntil('the editor is focused', { deadlineMs: 5000 }, () => (fake.peek().focused ? true : undefined));

    expect(fake.peek().selection.ranges[0]).toEqual({ anchor: 1, head: 2 });
    expect(fake.peek().focused).toBe(true);
    expect(legacy).toEqual([]);
  });

  it('given a setSelection past the end of the text, when it is posted, then nothing moves and the old script is not asked to throw', async () => {
    const { fake, client, legacy, post } = setup();

    post({ type: 'setSelection', start: 0, end: 99 });
    await settled(client);

    expect(fake.peek().selection.ranges[0]).toEqual({ anchor: 0, head: 0 });
    expect(legacy).toEqual([]);
  });

  it('given a caret, when insertAt is posted, then the text goes in there, the caret ends after it, and one undo takes it back', async () => {
    const { fake, client, legacy, post } = setup();
    await client.select(1);

    post({ type: 'insertAt', text: 'XY' });
    await settled(client);

    expect(fake.text()).toBe('aXYbc');
    expect(fake.peek().selection.ranges[0]).toEqual({ anchor: 3, head: 3 });
    await client.undo();
    expect(fake.text()).toBe('abc');
    expect(legacy).toEqual([]);
  });

  it('given a negative offset, when insertAt is posted, then the caret sits that many characters before the end of the insert', async () => {
    const { fake, client, post } = setup();
    await client.select(3);

    post({ type: 'insertAt', text: '()', offset: -1 });
    await settled(client);

    expect(fake.text()).toBe('abc()');
    expect(fake.peek().selection.ranges[0]).toEqual({ anchor: 4, head: 4 });
  });

  it('given a selection, when insertAt is posted, then the insert replaces it', async () => {
    const { fake, client, post } = setup();
    await client.select(0, 2);

    post({ type: 'insertAt', text: 'Z' });
    await settled(client);

    expect(fake.text()).toBe('Zc');
    expect(fake.peek().selection.ranges[0]).toEqual({ anchor: 1, head: 1 });
  });

  it('given text with CRLF, when insertAt is posted, then it goes in as LF and the offset counts LF', async () => {
    const { fake, client, post } = setup();
    await client.select(3);

    post({ type: 'insertAt', text: 'a\r\nb', offset: -1 });
    await settled(client);

    expect(fake.text()).toBe('abca\nb');
    expect(fake.peek().selection.ranges[0]).toEqual({ anchor: 5, head: 5 });
  });

  it('given an offset past the end of the insert or before its start, when insertAt is posted, then the caret is held at the nearest end of the insert', async () => {
    const { fake, client, legacy, post } = setup();
    await client.select(1);

    post({ type: 'insertAt', text: 'xy', offset: 5 });
    await settled(client);
    expect(fake.text()).toBe('axybc');
    expect(fake.peek().selection.ranges[0]).toEqual({ anchor: 3, head: 3 });

    post({ type: 'insertAt', text: 'Q', offset: -9 });
    await settled(client);
    expect(fake.text()).toBe('axyQbc');
    expect(fake.peek().selection.ranges[0]).toEqual({ anchor: 3, head: 3 });
    expect(legacy).toEqual([]);
  });

  it('given no editor behind the engine yet or a lost channel, when insertAt is posted, then nothing is sent to the old script and nothing is repeated', async () => {
    const legacy: ToEditorMessage[] = [];
    const unbound = createEditorClient(createDeferredEngine(() => undefined));
    createForwardingPost(unbound, (msg) => legacy.push(msg))({ type: 'insertAt', text: 'x' });
    const closed = createEditorClient({ request: () => Promise.reject(Object.assign(new Error('gone'), { code: 'closed' })), listen: () => () => undefined });
    createForwardingPost(closed, (msg) => legacy.push(msg))({ type: 'insertAt', text: 'x' });
    await Promise.all([settled(unbound), settled(closed)]);
    expect(legacy).toEqual([]);
  });

  it('given a caret, when typeText is posted, then the keystroke is typed through the api as one undo step and the old path saw nothing', async () => {
    const { fake, client, legacy, post } = setup();
    await client.select(3);

    post({ type: 'typeText', text: ':' });
    await settled(client);

    expect(fake.text()).toBe('abc:');
    expect(fake.peek().selection.ranges[0]).toEqual({ anchor: 4, head: 4 });
    await client.undo();
    expect(fake.text()).toBe('abc');
    expect(legacy).toEqual([]);
  });

  it('given a text of more than a keystroke, a host that cannot type, or no editor yet, when typeText is posted, then nothing changes and nothing goes to the old script', async () => {
    const { fake, client, legacy, post } = setup();
    post({ type: 'typeText', text: 'x'.repeat(65) });
    const noType = createFakeEditor({ text: 'abc', typing: false });
    createForwardingPost(createEditorClient(noType.engine), (msg) => legacy.push(msg))({ type: 'typeText', text: '(' });
    createForwardingPost(createEditorClient(createDeferredEngine(() => undefined)), (msg) => legacy.push(msg))({ type: 'typeText', text: '(' });
    await settled(client);

    expect(fake.text()).toBe('abc');
    expect(noType.text()).toBe('abc');
    expect(legacy).toEqual([]);
  });

  it('given no editor behind the engine yet, when focus or setSelection is posted, then they are logged and nothing goes to the old script', async () => {
    const legacy: ToEditorMessage[] = [];
    const unbound = createEditorClient(createDeferredEngine(() => undefined));
    const post = createForwardingPost(unbound, (msg) => legacy.push(msg));

    post({ type: 'focus' });
    post({ type: 'setSelection', start: 1, end: 1 });
    await settled(unbound);

    expect(legacy).toEqual([]);
  });

  it('given the ten keys EditorInput sends, when updateConfig is posted, then it is applied through the typed API', async () => {
    const { client, legacy, post } = setup();
    post({ type: 'updateConfig', config: { wordWrap: true, showWhitespace: true, isDark: true, fontSize: 16, lineHeight: 24, tabSize: 2, cursorColor: '#1', selectionColor: '#2', backgroundColor: '#3', gutterColor: '#4', borderColor: '#5' } });
    await settled(client);
    const config = await client.setConfig({});
    expect(config).toMatchObject({ ok: true, value: { wrap: true, whitespace: true, fontSize: 16, tabSize: 2, palette: { dark: true, gutter: '#4' } } });
    expect(legacy).toEqual([]);
  });

  it('given an updateConfig with a language, when it is posted, then it is applied through the typed API as configure({language}) and nothing goes to the old script', async () => {
    const { client, legacy, post } = setup();
    post({ type: 'updateConfig', config: { language: 'javascript' } });
    await settled(client);
    expect(await client.setConfig({})).toMatchObject({ ok: true, value: { language: 'javascript' } });
    expect(legacy).toEqual([]);
  });

  it('given an updateConfig with a key the typed API does not carry, when it is posted, then nothing goes to the old script and the editor keeps its config', async () => {
    const { client, fake, legacy, post } = setup();
    const before = await client.setConfig({});
    post({ type: 'updateConfig', config: { initialText: 'x', wordWrap: true } });
    await settled(client);
    expect(legacy).toEqual([]);
    expect(await client.setConfig({})).toEqual(before);
    expect(fake.peek().revision).toBe(0);
  });
});
