import { readerDiscussion } from '@lib/app-platform';
import { withPageContext } from '../domain/workspaceTabs/pageContext';
import { usePageContextStore } from './pageContextStore';
import type { CheckoutRow } from '../domain/workspaceCatalog';
import { Logger } from '@lib/logging';
import { useRef, useState, useSyncExternalStore } from 'react';
import { RcaUnavailable, WorktreeMissing, resumeCommand, type T3ComposerEntry, type T3Effort } from '../domain/t3Mobile';
import type { T3Conversation } from '../domain/t3Mobile';
import { useSavedPair, useT3Catalog, useT3Home } from './t3MobileQueries';
import { useCodingAgent } from './useCases';
import { useConversation } from './useConversation';

function createNoticeStore() {
  let text = '';
  let timer: ReturnType<typeof setTimeout> | undefined;
  const listeners = new Set<() => void>();
  function write(next: string) {
    clearTimeout(timer);
    text = next;
    for (const listener of listeners) listener();
    if (text) timer = setTimeout(() => write(''), 4000);
  }
  return {
    snapshot: () => text,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
        if (listeners.size === 0) clearTimeout(timer);
      };
    },
    write,
  };
}

/** The choice a person means by its name or its slug, in any case. */
function named<T extends { slug: string; name: string }>(choices: readonly T[], typed: string): T | undefined {
  const name = typed.toLowerCase();
  return choices.find(row => row.name.toLowerCase() === name || row.slug.toLowerCase() === name);
}

export function useT3Mobile(hostOpen: boolean, threadId?: string, checkoutId?: string) {
  const { run, newId } = useCodingAgent();
  const { pair, failed: restoreFailed, remember: rememberPair } = useSavedPair();
  const homeLoad = useT3Home(pair, !threadId && !hostOpen);
  const { query: catalogLoad, replace: replaceCatalog } = useT3Catalog(pair, !threadId && hostOpen);
  const conversation = useConversation(pair, threadId, checkoutId);
  const { connected, conversation: imageSession, snapshot, ...connection } = useSyncExternalStore(conversation.subscribe, conversation.snapshot, conversation.serverSnapshot);

  const localFailure = hostOpen ? catalogLoad.failureReason : homeLoad.failureReason;
  const offline = threadId ? connection.offline : localFailure instanceof RcaUnavailable;
  const worktreeMissing = threadId ? connection.worktreeMissing : localFailure instanceof WorktreeMissing;
  const [sendError, setSendError] = useState<{ session: T3Conversation; message: string }>();
  const error = restoreFailed
    ? 'Could not load the saved connection.'
    : threadId
      ? connection.error || (sendError?.session === imageSession ? sendError?.message ?? '' : '')
      : localFailure?.message ?? '';

  const [busy, setBusy] = useState(false);
  const [modelPickerOpen, setModelPickerOpen] = useState(false);
  const [effortPicker, setEffortPicker] = useState<{ instance: string; model: string; option: T3Effort }>();
  const [draft, setDraft] = useState('');
  const draftText = useRef('');
  const [notices] = useState(createNoticeStore);
  const notice = useSyncExternalStore(notices.subscribe, notices.snapshot, notices.snapshot);
  const showNotice = notices.write;
  const pickedSkill = useRef<string | undefined>(undefined);

  function changeDraft(next: string) {
    if (pickedSkill.current !== next.trimStart().split(/\s/, 1)[0]) pickedSkill.current = undefined;
    draftText.current = next;
    setDraft(next);
  }

  function pickSuggestion(row: T3ComposerEntry, leading: boolean) {
    if (row.kind === 'command' && row.token === resumeCommand.token) {
      showNotice(resumeCommand.description);
      return true;
    }
    if (leading) pickedSkill.current = row.kind === 'skill' ? row.token : undefined;
    return false;
  }
  const pending = useRef<{ text: string; id: string } | null>(null);
  const sending = useRef(false);
  function retry() {
    setSendError(undefined);
    if (!pair) return;
    if (threadId) conversation.retry();
    else if (hostOpen) void catalogLoad.refetch();
    else void homeLoad.refetch();
  }

  async function connect(endpoint: string, code: string, signal: AbortSignal) {
    const saved = await run({ kind: 'PairDesktop', endpoint, code, signal });
    if (!signal.aborted) rememberPair(saved);
  }

  // Each says whether the command was carried out: one that was not leaves the draft as it is.
  async function applyEffort(session: T3Conversation, id: string, argument: string | undefined): Promise<boolean> {
    const selection = snapshot?.thread.modelSelection;
    let failure = argument ? `Could not apply effort ${argument}.` : 'Could not open the effort picker.';
    const isCurrent = () => conversation.snapshot().conversation === session;
    const refuse = () => {
      if (isCurrent()) showNotice(failure);
      return false;
    };
    try {
      const models = selection && await session.models(selection.instanceId);
      const effort = models?.find(row => row.slug === selection?.model)?.effort;
      if (!isCurrent() || !effort || !selection) return refuse();
      if (!argument) {
        setEffortPicker({ instance: selection.instanceId, model: selection.model, option: effort });
        setModelPickerOpen(true);
        return true;
      }
      const choice = named(effort.choices, argument);
      failure = `Could not apply effort ${choice?.name ?? argument}.`;
      if (!choice) return refuse();
      await session.setModel(id, selection.instanceId, selection.model, { id: effort.id, value: choice.slug });
      return true;
    } catch {
      Logger.warn('coding_agent.t3.effort_command_failed');
      return refuse();
    }
  }

  async function applyModel(session: T3Conversation, id: string, argument: string | undefined): Promise<boolean> {
    const thread = snapshot?.thread;
    const provider = thread?.modelSelection?.instanceId ?? thread?.providerInstanceId;
    if (!provider) throw new Error('The model picker is unavailable for this chat.');
    if (!argument) {
      setModelPickerOpen(true);
      return true;
    }
    const choices = await session.models(provider);
    if (conversation.snapshot().conversation !== session) return false;
    await session.setModel(id, provider, named(choices, argument)?.slug ?? argument);
    return true;
  }

  async function sendPrompt(session: T3Conversation, id: string, text: string): Promise<boolean> {
    const reader = readerDiscussion.get();
    const prompt = reader ? reader.text + '\n\nFollow-up\n' + text : text;
    await session.send(id, withPageContext(prompt, usePageContextStore.getState().element));
    if (reader && pair && threadId) {
      readerDiscussion.sent(reader, id, text, threadId, pair.endpoint);
      conversation.deliverReaderAnswers();
    }
    usePageContextStore.getState().clear();
    return true;
  }

  function perform(session: T3Conversation, id: string, text: string, typed: string, isPickedSkill: boolean): Promise<boolean> {
    const command = /^\/(model|effort)(?:\s+([^\r\n\u2028\u2029]+))?$/i.exec(typed.trimEnd());
    if (!command || isPickedSkill) return sendPrompt(session, id, text);
    const apply = command[1].toLowerCase() === 'effort' ? applyEffort : applyModel;
    return apply(session, id, command[2]?.trim());
  }

  /** Sends the draft, or a one-tap `reply` that leaves the draft as it is. */
  async function send(reply?: string) {
    const typed = reply ?? draft;
    const text = typed.trim();
    const session = conversation.snapshot().conversation;
    if (!connected || !session || !text || sending.current) return;
    const leading = text.split(/\s/, 1)[0];
    const isPickedSkill = leading === pickedSkill.current;
    if (!isPickedSkill && leading.toLowerCase() === resumeCommand.token &&
        session.commands?.some(row => row.token === resumeCommand.token)) {
      showNotice(resumeCommand.description);
      return;
    }
    showNotice('');
    sending.current = true;
    setBusy(true);
    if (pending.current?.text !== text)
      pending.current = { text, id: newId() };
    try {
      if (!await perform(session, pending.current.id, text, typed, isPickedSkill)) return;
      if (conversation.snapshot().conversation !== session) return;
      setSendError(undefined);
      if (reply === undefined && draftText.current === draft) changeDraft('');
      pending.current = null;
    } catch (e) {
      if (conversation.snapshot().conversation === session) setSendError({ session, message: e instanceof Error ? e.message : 'Sending failed.' });
    } finally {
      sending.current = false;
      setBusy(false);
    }
  }
  return {
    pair,
    connect,
    connected,
    snapshot,
    imageSession: connected ? imageSession : undefined,
    catalog: catalogLoad.data,
    replaceCatalog,
    home: homeLoad.data,
    updateCheckout(row: CheckoutRow) {
      replaceCatalog(current => current && {...current, checkouts:current.checkouts.map(r => r.id === row.id ? row : r)});
    },
    busy,
    offline,
    worktreeMissing,
    error,
    retry,
    send,
    modelPickerOpen,
    effortPicker,
    setModelPickerOpen(open: boolean) {
      if (!open) setEffortPicker(undefined);
      setModelPickerOpen(open);
    },
    draft,
    notice,
    pickSuggestion,
    changeDraft,
  };
}
