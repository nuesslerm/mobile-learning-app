import { closeBrackets } from '@codemirror/autocomplete';
import { defaultKeymap, history, indentWithTab, undo, undoDepth } from '@codemirror/commands';
import { cpp } from '@codemirror/lang-cpp';
import { python } from '@codemirror/lang-python';
import { indentUnit } from '@codemirror/language';
import { EditorState, StateEffect } from '@codemirror/state';
import { EditorView, keymap } from '@codemirror/view';
import { classify, createDocumentMirror, createEditorClient, createEditorEngine, enclosingBlock, unwrap, type ApplyParams, type CompletionEntry, type EditorEvent, type EngineCore, type EngineOptions, type Language } from '@lib/code-editor-api';
import { waitUntil } from '@lib/waits';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { createCm6Host, revisionField, setRevisionBase, typingCalls } from '../../../../../data/editor/cm6/cm6Host';
import { marksField } from '../../../../../data/editor/cm6/cm6Marks';
import { completionExtensions } from '../../../../../data/editor/cm6/completionExtension';

// A wait on a condition returns the moment it holds: this only ends a hang, so it is far past anything a loaded machine takes.
const HANG_MS = 30_000;

// A real EditorView in jsdom whose own update listener is broken: the host's pump must not depend on it.
const views: EditorView[] = [];
afterEach(() => {
  for (const view of views.splice(0)) view.destroy();
});

function mount(doc: string, options: { language?: Language; engine?: Pick<EngineOptions, 'now' | 'yieldToEvents' | 'treeSliceMs'>; completion?: { enabled: boolean; entries: readonly CompletionEntry[] }; brokenListener?: boolean; indent?: string } = {}) {
  const language = options.language ?? 'python';
  setRevisionBase(0);
  const swallowed: unknown[] = [];
  const completion = options.completion ? completionExtensions({ language, enabled: options.completion.enabled, entries: options.completion.entries, onOpenChange: (open) => core?.ingestCompletion(open) }) : [];
  const extensions = [language === 'cpp' ? cpp() : python(), history(), closeBrackets(), ...(options.indent === undefined ? [] : [indentUnit.of(options.indent)]), marksField, revisionField, typingCalls, EditorView.exceptionSink.of((error) => swallowed.push(error)), ...(options.brokenListener === false ? [] : [EditorView.updateListener.of(() => { throw new Error('the listener broke'); })]), completion, keymap.of([...defaultKeymap, indentWithTab])];
  const view = new EditorView({ state: EditorState.create({ doc, extensions }), parent: document.body.appendChild(document.createElement('div')) });
  views.push(view);
  let core: EngineCore | null = null;
  const errors: unknown[] = [];
  const host = createCm6Host({
    view: () => view,
    core: () => core,
    languages: () => ['python'],
    language: () => language,
    configure: () => ({ ok: false, error: { code: 'internal', message: 'not under test' } }),
    buildState: (text) => EditorState.create({ doc: text, extensions }),
  });
  core = createEditorEngine(host, { ...options.engine, instance: 'host-test', logError: (error) => errors.push(error) });
  const events: EditorEvent[] = [];
  core.listen(['changed'], (event) => events.push(event));
  return { view, core, host, events, swallowed, errors };
}

describe('the CodeMirror host', () => {
  it('given an update listener that throws on every update, when edits happen, then the next request still delivers every revision in order', async () => {
    // Given a view whose listener throws, and two edits made with nothing pumping them
    const { view, core, events, swallowed } = mount('abc');
    view.dispatch({ changes: { from: 0, insert: 'x' } });
    view.dispatch({ changes: { from: 0, insert: 'y' } });
    expect(swallowed).toHaveLength(2);
    expect(core.revision()).toBe(0);

    // When a request runs
    const reply = await core.request('read', {});

    // Then both revisions were delivered, in order, each with its own change list
    expect(events).toMatchObject([
      { from: 0, to: 1, changes: [{ from: 0, to: 0, insert: 'x' }], origin: 'api' },
      { from: 1, to: 2, changes: [{ from: 0, to: 0, insert: 'y' }], origin: 'api' },
    ]);
    expect(reply).toMatchObject({ ok: true, revision: 2, value: { text: 'yxabc' } });
  });

  // jsdom has no layout, so what is asserted is the intent the host gives CodeMirror: a transaction that scrolls the head into view at the nearest edge
  it('given a select step with reveal, when it lands, then the transaction asks the view to scroll to the caret and moves the selection, and one without reveal asks for no scroll', async () => {
    const { view, core } = mount('line one\nline two\nline three', { brokenListener: false });
    const client = createEditorClient(core);
    const asksToScroll: boolean[] = [];
    view.dispatch({ effects: StateEffect.appendConfig.of(EditorView.updateListener.of((update) => asksToScroll.push(update.transactions.some((tr) => tr.scrollIntoView)))) });
    asksToScroll.length = 0;

    unwrap(await client.select(12, undefined, { reveal: true }));
    unwrap(await client.select(2));

    expect(asksToScroll).toEqual([true, false]);
    expect(view.state.selection.main.head).toBe(2);
    unwrap(await client.select(20, 14, { reveal: true }));
    expect(view.state.selection.main).toMatchObject({ anchor: 20, head: 14 });
    expect(unwrap(await client.marks()).revealed).toEqual({ from: 14, to: 14 });
  });

  it('given dispatches typed, unannotated and undone, when they are delivered, then they are user, api and history', async () => {
    const { view, core, events } = mount('');
    view.dispatch({ changes: { from: 0, insert: 'a' }, userEvent: 'input.type', selection: { anchor: 1 } });
    view.dispatch({ changes: { from: 1, insert: 'b' } });
    undo(view);
    await core.request('read', {});
    expect(events.map((event) => event.type === 'changed' && event.origin)).toEqual(['user', 'api', 'history']);
    expect(events[0]).toMatchObject({ selection: { ranges: [{ anchor: 1, head: 1 }], main: 0 } });
  });

  it('given more edits than the host keeps between pumps, when they are delivered, then the gap shows in from and a mirror resyncs to the document', async () => {
    // Given a mirror and seventy edits nothing pumped
    const { view, core, events } = mount('');
    const mirror = await createDocumentMirror(core, () => undefined);
    for (let i = 0; i < 70; i += 1) view.dispatch({ changes: { from: view.state.doc.length, insert: String(i % 10) } });

    // When a request runs
    await core.request('read', {});

    // Then the first delivered event does not follow the mirror's revision, and the mirror catches up by reading
    expect(events[0]).toMatchObject({ from: 6, to: 7 });
    await waitUntil('the mirror resyncs to the view', { deadlineMs: HANG_MS }, () => (mirror.text() === view.state.doc.toString() ? true : undefined));
    expect(mirror.revision()).toBe(70);
  });

  const typeStep = (text: string): ApplyParams => ({ steps: [{ op: 'type', text }] });

  it('given the caret at the end, when "(" is typed through the api, then closeBrackets adds the pair as one api change with the caret between, and one undo takes it back', async () => {
    // Given a document and the engine over a view with closeBrackets
    const { view, core, events } = mount('f');
    view.dispatch({ selection: { anchor: 1 } });

    // When a keystroke is typed through the typed API
    const reply = await core.request('apply', typeStep('('));

    // Then the pair is there, the caret sits between, the change is the call's and one undo step
    expect(view.state.doc.toString()).toBe('f()');
    expect(view.state.selection.main.head).toBe(2);
    expect(reply).toMatchObject({ ok: true, value: { landed: [null] } });
    expect(events).toMatchObject([{ origin: 'api', changes: [{ from: 1, to: 1, insert: '()' }] }]);
    undo(view);
    expect(view.state.doc.toString()).toBe('f');
  });

  it('given a pair the api auto-closed, when ")" is typed through the api, then it steps over the closer: the text stays and the caret moves past it', async () => {
    // Given "(" typed through the api, which closed the pair and tracked it
    const { view, core } = mount('f');
    view.dispatch({ selection: { anchor: 1 } });
    await core.request('apply', typeStep('('));

    // When ")" is typed
    const reply = await core.request('apply', typeStep(')'));

    // Then the text is the same, the caret is past the closer, and the one change CodeMirror records replaces the closer with itself
    expect(view.state.doc.toString()).toBe('f()');
    expect(view.state.selection.main.head).toBe(3);
    expect(reply).toMatchObject({ ok: true, value: { changes: [{ from: 2, to: 3, insert: ')' }] } });
  });

  it('given a plain character, when it is typed through the api, then it is inserted at the caret as an api change', async () => {
    const { view, core, events } = mount('ab');
    view.dispatch({ selection: { anchor: 1 } });

    await core.request('apply', typeStep('x'));

    expect(view.state.doc.toString()).toBe('axb');
    expect(events).toMatchObject([{ origin: 'api', changes: [{ from: 1, to: 1, insert: 'x' }] }]);
  });

  it('given the person typing before and after an api keystroke, when undo runs, then there are three steps in that order', async () => {
    const { view, core } = mount('');
    view.dispatch({ changes: { from: 0, insert: 'a' }, userEvent: 'input.type', selection: { anchor: 1 } });
    await core.request('apply', typeStep('b'));
    view.dispatch({ changes: { from: 2, insert: 'c' }, userEvent: 'input.type', selection: { anchor: 3 } });
    expect(view.state.doc.toString()).toBe('abc');

    undo(view);
    expect(view.state.doc.toString()).toBe('ab');
    undo(view);
    expect(view.state.doc.toString()).toBe('a');
    undo(view);
    expect(view.state.doc.toString()).toBe('');
  });

  it('given a view that is not typing through the api, when the person types, then the change is the person\'s: the call marker does not leak', async () => {
    const { view, core, events } = mount('');
    await core.request('apply', typeStep('a'));
    view.dispatch({ changes: { from: 1, insert: 'b' }, userEvent: 'input.type', selection: { anchor: 2 } });
    await core.request('read', {});

    expect(events.map((event) => event.type === 'changed' && event.origin)).toEqual(['api', 'user']);
  });

  it('given a page with the hidden blur button, when the api blurs the editor, then the focus goes to the button and is released next frame', async () => {
    // Given a focused editor in a page that has the button the page html carries
    const { view, core } = mount('abc');
    const button = document.createElement('button');
    button.id = 'kb-blur-target';
    document.body.appendChild(button);
    view.focus();
    expect(view.hasFocus).toBe(true);
    const frames: FrameRequestCallback[] = [];
    const raf = window.requestAnimationFrame;
    window.requestAnimationFrame = (callback) => frames.push(callback);

    try {
      // When the api blurs it
      const reply = await core.request('view', { focus: false });

      // Then the editor has let go with the button holding the focus, and a frame later nothing does
      expect(reply).toMatchObject({ ok: true, value: { focused: false } });
      expect(view.hasFocus).toBe(false);
      expect(document.activeElement).toBe(button);
      frames.forEach((frame) => frame(0));
      expect(document.activeElement).not.toBe(button);
    } finally {
      window.requestAnimationFrame = raf;
      button.remove();
    }
  });

  it('given a page without that button, when the api blurs the editor, then the editor is blurred directly', async () => {
    const { view, core } = mount('abc');
    view.focus();

    const reply = await core.request('view', { focus: false });

    expect(reply).toMatchObject({ ok: true, value: { focused: false } });
    expect(view.hasFocus).toBe(false);
  });
});

describe('the CodeMirror host answering tree', () => {
  const python3 = 'def f(xs):\n    for x in xs:\n        print(x)\n    return 1\n';
  const manyLines = (count: number) => Array.from({ length: count }, (_, index) => `x${index} = ${index} + 1`).join('\n');

  it('given a real EditorView with python(), when the def and for snippet is requested, then the outline has the for inside the def inside the script, with CodeMirror\'s own offsets', async () => {
    const { core } = mount(python3);

    const value = unwrap(await core.request('tree', {}));

    expect(value).toMatchObject({ language: 'python', complete: true, parsedTo: python3.length, root: { type: 'Script', from: 0, to: python3.length } });
    const body = value.root?.children?.[0]?.children?.[0];
    const loop = body?.children?.[0];
    expect(value.root?.children?.[0]?.type).toBe('FunctionDefinition');
    expect(python3.startsWith('for x in xs:', loop?.from)).toBe(true);
    expect(python3.slice(0, loop?.from)).toBe('def f(xs):\n    ');
    expect(enclosingBlock(value, python3, python3.indexOf('print') + 2)?.owner?.type).toBe('ForStatement');
  });

  it('given a c++ view, when a function is requested, then the compound statement is the function body', async () => {
    const source = 'int main() {\n  return 0;\n}\n';
    const { core } = mount(source, { language: 'cpp' });

    const value = unwrap(await core.request('tree', {}));

    const definition = value.root?.children?.[0];
    expect(classify('cpp', definition as never)).toBe('compound');
    expect(definition?.children?.[0]?.type).toBe('CompoundStatement');
  });

  // The tree budget is read off two clocks, the engine's and the parser's. Here the engine's moves a millisecond each time it gives the page a
  // turn and the parser always finds its deadline passed after one step, so how far a parse gets is a count of slices, never the machine's speed.
  function slicedClock() {
    let now = 0;
    let yields = 0;
    const engine = { now: () => now, treeSliceMs: 1, yieldToEvents: async () => { yields += 1; now += 1; } };
    return { engine, yields: () => yields };
  }
  async function withParserOutOfTime<T>(body: () => Promise<T>): Promise<T> {
    let clock = Date.now();
    // oxlint-disable-next-line no-restricted-properties -- spy on the global clock the parser reads, not a project module
    const spy = vi.spyOn(Date, 'now').mockImplementation(() => (clock += 1_000));
    try {
      return await body();
    } finally {
      spy.mockRestore();
    }
  }
  // each answer that ran out of budget is followed by another on the parse it left, until the tree is complete
  async function untilComplete(core: EngineCore) {
    for (;;) {
      const value = unwrap(await core.request('tree', { budgetMs: 1_000 }));
      if (value.complete) return value;
    }
  }

  it('given a long document and no budget, when the tree is requested, then it says how far the parse got and that it is not complete; given time, it completes', async () => {
    const doc = manyLines(700);
    const { core } = mount(doc);

    const first = await withParserOutOfTime(async () => unwrap(await core.request('tree', { budgetMs: 0 })));
    const second = await untilComplete(core);

    expect(doc.length).toBeGreaterThan(6_000);
    expect(first.complete).toBe(false);
    expect(first.parsedTo).toBeLessThan(doc.length);
    expect(second).toMatchObject({ complete: true, parsedTo: doc.length });
  });

  it('given a very long document and a small budget, when the tree is requested, then the engine gave the page turns between slices and a later request with more budget completes', async () => {
    const doc = manyLines(7_000);
    const clock = slicedClock();
    const { core } = mount(doc, { engine: clock.engine });

    const first = await withParserOutOfTime(async () => unwrap(await core.request('tree', { budgetMs: 15 })));
    // the turns the small budget gave: counted before the later request, which yields as many times as the machine's speed needs
    const turns = clock.yields();
    const second = await untilComplete(core);

    expect(doc.length).toBeGreaterThan(100_000);
    expect(first.complete).toBe(false);
    expect(turns).toBe(15);
    expect(second.complete).toBe(true);
  });

  it('given an edit while the parse waits for a turn, when the parse resumes, then the reply is incomplete and names the revision before the edit', async () => {
    const doc = manyLines(6_000);
    const release: (() => void)[] = [];
    const { core, view } = mount(doc, { engine: { treeSliceMs: 1, yieldToEvents: () => new Promise<void>((resolve) => release.push(resolve)) } });

    const pending = core.request('tree', { budgetMs: 1_000 });
    await waitUntil('the parse waits for a turn', { deadlineMs: HANG_MS }, () => (release.length > 0 ? true : undefined));
    view.dispatch({ changes: { from: 0, insert: 'y = 0\n' } });
    // a request made while the tree waits delivers the edit to the engine: the queue is not held behind the parse
    await core.request('read', {});
    release.splice(0).forEach((resolve) => resolve());
    const reply = await pending;

    expect(reply).toMatchObject({ ok: true, base: 0, revision: 1, value: { complete: false, revision: 0 } });
  });

  it('given a tree call, then no changed event fires and the revision is unchanged', async () => {
    const { core, events } = mount(python3);

    await core.request('tree', {});
    await core.request('tree', { detail: 'full' });

    expect(events).toEqual([]);
    expect(core.revision()).toBe(0);
  });

  it('given a half-typed for header, when the tree is requested, then it has an error node and the def around it is still found', async () => {
    const broken = 'def f(xs):\n    for x in\n    return 1\n';
    const { core } = mount(broken);

    const value = unwrap(await core.request('tree', {}));

    expect(JSON.stringify(value.root)).toContain('"error":true');
    expect(enclosingBlock(value, broken, broken.indexOf('return') + 3)?.owner?.type).toBe('FunctionDefinition');
  });
});

describe('the CodeMirror host parsing another text', () => {
  const source = 'def f(xs):\n    for x in xs:\n        print(x)\n    return 1\n';
  const other = 'class A:\n    def g(self):\n        return 2\n';

  it('given the real host, when treeOf is asked for another text, then the snapshot covers that text and the document, the revision and the undo stack are unchanged', () => {
    // Given a view with an edit of its own in the undo stack
    const { view, core, host } = mount(source, { brokenListener: false });
    view.dispatch({ changes: { from: 0, insert: '# a\n' }, userEvent: 'input.type' });
    setRevisionBase(7);
    const before = { text: view.state.doc.toString(), depth: undoDepth(view.state), revision: core.revision() };

    // When another text is parsed through the host
    const snapshot = host.treeOf?.(other) as NonNullable<ReturnType<NonNullable<typeof host.treeOf>>>;
    const done = snapshot.work(other.length, 1000);
    const root = snapshot.read({ from: 0, to: other.length }, 'full');

    // Then the tree is the other text's, and nothing of the view moved
    expect(done).toBe(true);
    expect(snapshot).toMatchObject({ language: 'python', length: other.length });
    expect(root).toMatchObject({ type: 'Script', from: 0, to: other.length });
    expect(JSON.stringify(root)).toContain('ClassDefinition');
    expect({ text: view.state.doc.toString(), depth: undoDepth(view.state), revision: core.revision() }).toEqual(before);
    expect(EditorState.create({ extensions: [revisionField] }).field(revisionField).revision).toBe(7);
  });

  it('given a view with a two-space indent unit and one without, when the host is asked for it, then it says each', () => {
    expect(mount(source, { indent: '  ' }).host.indentUnit?.()).toBe('  ');
    expect(mount(source, { indent: '    ' }).host.indentUnit?.()).toBe('    ');
  });

  it('given a document with a triple-quoted string, when the statement after it is deleted through the engine, then the string\'s lines are untouched', async () => {
    const text = 'def f():\n    s = """\n    # inside"""\n    return s\n';
    const { core, view } = mount(text, { brokenListener: false });
    const from = text.indexOf('return s');

    const reply = await core.request('apply', { steps: [{ op: 'deleteNode', node: { from, to: from + 8 } }] });

    expect(reply).toMatchObject({ ok: true, revision: 1 });
    expect(view.state.doc.toString()).toBe('def f():\n    s = """\n    # inside"""\n');
  });

  it('given a triple-quoted string in a python block, when the block moves one level deeper through the engine, then the inner lines of the string keep their text and the caret goes with its line', async () => {
    const text = 'def f(x):\n    if x:\n        a = 1\n    s = """\n    inner\n  low"""\n    return s\n';
    const { core, view } = mount(text, { brokenListener: false });
    const from = text.indexOf('s = """');
    const to = text.indexOf('low"""') + 6;
    view.dispatch({ selection: { anchor: from + 2 } });
    const ifNode = { from: text.indexOf('if x:'), to: text.indexOf('a = 1') + 5 };

    const reply = await core.request('apply', { steps: [{ op: 'moveNode', node: { from, to }, to: { into: ifNode, at: 'end' } }] });

    expect(reply).toMatchObject({ ok: true, revision: 1 });
    const moved = 'def f(x):\n    if x:\n        a = 1\n        s = """\n    inner\n  low"""\n    return s\n';
    expect(view.state.doc.toString()).toBe(moved);
    expect(view.state.selection.main.head).toBe(moved.indexOf('s = """') + 2);
  });

  it('given a triple-quoted string in a python block, when the block is wrapped and then unwrapped through the engine, then the string keeps its inner lines and the text is the original', async () => {
    const text = 'def f(x):\n    s = """\n  inner\n    low"""\n    return s\n';
    const { core, view } = mount(text, { brokenListener: false, indent: '    ' });
    const node = { from: text.indexOf('s = """'), to: text.indexOf('low"""') + 6 };

    const wrapped = unwrap(await core.request('apply', { steps: [{ op: 'wrapNode', node, header: 'if x' }] }));

    expect(view.state.doc.toString()).toBe('def f(x):\n    if x:\n        s = """\n  inner\n    low"""\n    return s\n');
    unwrap(await core.request('apply', { steps: [{ op: 'unwrapNode', node: wrapped.landed[0] as { from: number; to: number } }] }));
    expect(view.state.doc.toString()).toBe(text);
  });

  it('given a python block with a triple-quoted string pasted at a shallow indent, when it is re-indented and a snippet is inserted through the engine, then the string keeps its inner lines and the snippet takes the block indent', async () => {
    const text = 'def f(x):\n  s = """\n inner\n      low"""\n  return s\n';
    const { core, view } = mount(text, { brokenListener: false, indent: '    ' });

    unwrap(await core.request('apply', { steps: [{ op: 'reindentBlock', node: { from: text.indexOf('s = """'), to: text.indexOf('return s') + 8 } }] }));
    const fixed = 'def f(x):\n    s = """\n inner\n      low"""\n    return s\n';
    expect(view.state.doc.toString()).toBe(fixed);
    unwrap(await core.request('apply', { steps: [{ op: 'insertSnippet', at: { before: { from: fixed.indexOf('return s'), to: fixed.indexOf('return s') + 8 } }, text: 'if s:\n    s = ""' }] }));

    expect(view.state.doc.toString()).toBe('def f(x):\n    s = """\n inner\n      low"""\n    if s:\n        s = ""\n    return s\n');
  });
});

describe('the CodeMirror host holding marks', () => {
  const TEN = '0123456789';
  const held = (view: EditorView) => view.state.field(marksField).marks.map(({ id, range }) => [id, range.from, range.to]);
  const drawn = (view: EditorView) => view.state.field(marksField).decorations.size;

  it('given marks set through the api, when the person types before them in one transaction with two changes, then the host and the engine hold the same ranges', async () => {
    // Given two marks and a view whose own update listener is broken (the host must not depend on it)
    const { view, core } = mount(TEN);
    unwrap(await core.request('view', { marks: { set: [{ id: 'a', kind: 'error', range: { from: 4, to: 6 } }, { id: 'b', kind: 'edit', range: { from: 8, to: 9 } }] } }));

    // When one transaction inserts before them and at the first one's start edge
    view.dispatch({ changes: [{ from: 0, insert: 'ab' }, { from: 4, insert: 'X' }] });
    const engine = unwrap(await core.request('view', {})).marks.map(({ id, range }) => [id, range.from, range.to]);

    // Then the inserted text stays outside, and the host's copy is the engine's
    expect(view.state.doc.toString()).toBe('ab0123X456789');
    expect(held(view)).toEqual([['a', 7, 9], ['b', 11, 12]]);
    expect(engine).toEqual(held(view));
  });

  it('given a mark and one transaction that deletes its text and inserts at its end, when it lands, then the mark is gone on both sides and does not take the inserted text', async () => {
    // Given a mark over "23"
    const { view, core } = mount(TEN);
    unwrap(await core.request('view', { marks: { set: [{ id: 'a', kind: 'error', range: { from: 2, to: 4 } }] } }));

    // When two adjacent changes delete it and insert right after it (a merged change list would keep the insert inside the mark)
    view.dispatch({ changes: [{ from: 2, to: 4 }, { from: 4, insert: 'X' }] });
    const engine = unwrap(await core.request('view', {})).marks;

    // Then neither the host nor the engine holds it, and nothing of it is drawn
    expect(held(view)).toEqual([]);
    expect(engine).toEqual([]);
    expect(drawn(view)).toBe(0);
  });

  it('given a hidden mark and an edit mark, when they are set, then only the edit mark is drawn', async () => {
    const { view, core } = mount(TEN);

    unwrap(await core.request('view', { marks: { set: [{ id: 'h', kind: 'error', range: { from: 1, to: 3 }, hidden: true }, { id: 'e', kind: 'edit', range: { from: 5, to: 7 } }] } }));

    expect(held(view)).toEqual([['h', 1, 3], ['e', 5, 7]]);
    expect(drawn(view)).toBe(1);
  });

  it('given a reveal, when view runs, then the text, the selection, the focus and the revision are unchanged and no event fires', async () => {
    const { view, core, events } = mount(TEN);
    view.dispatch({ selection: { anchor: 2 } });
    await core.request('read', {});

    const reply = unwrap(await core.request('view', { reveal: { from: 6, to: 9 } }));

    expect(reply).toMatchObject({ focused: false, revealed: { from: 6, to: 9 } });
    expect(view.state.doc.toString()).toBe(TEN);
    expect(view.state.selection.main.head).toBe(2);
    expect(core.revision()).toBe(0);
    expect(events).toEqual([]);
  });
});

describe('the CodeMirror host with completion', () => {
  // jsdom has no layout: the popup measures a text range to place itself, which the flow harness's frames answer with nothing as well
  beforeAll(() => {
    const proto = Range.prototype as { getClientRects?: () => unknown; getBoundingClientRect?: () => unknown };
    proto.getClientRects ??= () => [];
    proto.getBoundingClientRect ??= () => ({ x: 0, y: 0, top: 0, left: 0, right: 0, bottom: 0, width: 0, height: 0 });
  });
  const entries: CompletionEntry[] = [{ label: 'nums', type: 'variable', detail: 'List[int]' }];
  const eventually = (check: () => boolean, message: string) => waitUntil(message, { deadlineMs: HANG_MS }, () => (check() ? true : undefined));
  const labelsOf = (): string[] => Array.from(document.querySelectorAll('.cm-tooltip-autocomplete li[role=option]'), (option) => option.textContent ?? '');
  const key = (view: EditorView, name: string, keyCode: number) => view.contentDOM.dispatchEvent(new KeyboardEvent('keydown', { key: name, keyCode, bubbles: true, cancelable: true }));
  async function typed(core: EngineCore, text: string) {
    for (const char of text) await core.request('apply', { steps: [{ op: 'type', text: char }] });
  }
  async function opened(text = 'ret') {
    const page = mount('', { completion: { enabled: true, entries }, brokenListener: false });
    page.view.focus();
    await typed(page.core, text);
    await eventually(() => labelsOf().length > 0, 'the completion never opened');
    return page;
  }

  it('given python and entries, when r, e, t are typed through the api, then the list opens with return first', async () => {
    await opened();

    expect(labelsOf()[0]).toBe('return');
  });

  it('given the list open, when the host completes, then the text is return as one api change and one undo restores ret', async () => {
    const { core, view, events } = await opened();
    const before = events.length;

    const reply = await core.request('apply', { steps: [{ op: 'complete' }] });

    expect(reply).toMatchObject({ ok: true });
    expect(view.state.doc.toString()).toBe('return');
    expect(events.slice(before)).toMatchObject([{ origin: 'api', changes: [{ from: 0, to: 3, insert: 'return' }] }]);
    await core.request('history', { direction: 'undo' });
    expect(view.state.doc.toString()).toBe('ret');
  });

  it('given the list open, when a finger presses the return option, then it is accepted as the person\'s own change with its own undo step and the list is gone', async () => {
    const { core, view, events } = await opened();
    const before = events.length;
    const option = Array.from(document.querySelectorAll('.cm-tooltip-autocomplete li[role=option]')).find((li) => li.textContent === 'return') as HTMLElement;

    option.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true, button: 0 }));
    await core.request('read', {});

    expect(view.state.doc.toString()).toBe('return');
    expect(events.slice(before)).toMatchObject([{ origin: 'user' }]);
    await eventually(() => labelsOf().length === 0, 'the list stayed open');
    await core.request('history', { direction: 'undo' });
    expect(view.state.doc.toString()).toBe('ret');
  });

  it('given the list open, when Enter is pressed, then a new line is inserted and nothing is accepted', async () => {
    const { view } = await opened();

    key(view, 'Enter', 13);

    expect(view.state.doc.toString()).toBe('ret\n');
  });

  it('given the list open, when Tab is pressed, then it is accepted; given it closed, Tab indents', async () => {
    const { view } = await opened();

    key(view, 'Tab', 9);
    expect(view.state.doc.toString()).toBe('return');

    const closed = mount('x', { completion: { enabled: true, entries }, brokenListener: false });
    closed.view.focus();
    key(closed.view, 'Tab', 9);
    expect(closed.view.state.doc.toString()).toMatch(/^\s+x$|^x\s+$/);
  });

  it('given the list open, when focus leaves for 300 ms, then it closes; given focus back within 50 ms, it stays', async () => {
    // the grace is the page's own timer: it runs on a clock the test moves, so how long the focus was away is what the test says and not what
    // a loaded machine made of a 50 ms wait
    const away = await opened();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    try {
      away.view.contentDOM.blur();
      vi.advanceTimersByTime(300);
    } finally {
      vi.useRealTimers();
    }
    await eventually(() => labelsOf().length === 0, 'the list stayed open after the focus left');
    away.view.destroy();

    const back = await opened();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    try {
      back.view.contentDOM.blur();
      vi.advanceTimersByTime(50);
      back.view.focus();
      vi.advanceTimersByTime(300);
    } finally {
      vi.useRealTimers();
    }
    expect(labelsOf().length).toBeGreaterThan(0);
  });

  it('given a completion just accepted, when an opening bracket is typed through the api, then closeBrackets adds the pair', async () => {
    const { core, view } = await opened();
    await core.request('apply', { steps: [{ op: 'complete' }] });

    await core.request('apply', { steps: [{ op: 'type', text: '(' }] });

    expect(view.state.doc.toString()).toBe('return()');
  });

  it('given completion switched off, when ret is typed and 400 ms pass, then there is no list and no autocomplete attribute', async () => {
    const { core, view } = mount('', { completion: { enabled: false, entries }, brokenListener: false });
    view.focus();

    // the page's completion delay runs on a clock the test moves: 400 ms pass because the test says so
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    try {
      await typed(core, 'ret');
      vi.advanceTimersByTime(400);
    } finally {
      vi.useRealTimers();
    }

    expect(document.querySelector('.cm-tooltip-autocomplete')).toBeNull();
    expect(view.contentDOM.getAttribute('aria-autocomplete')).toBeNull();
  });

  it('given the host completes with nothing open, then the call is ok and changes nothing', async () => {
    const { core, view } = mount('abc', { completion: { enabled: true, entries }, brokenListener: false });

    const reply = await core.request('apply', { steps: [{ op: 'complete' }] });

    expect(reply).toMatchObject({ ok: true, value: { changes: [] } });
    expect(view.state.doc.toString()).toBe('abc');
  });
});
