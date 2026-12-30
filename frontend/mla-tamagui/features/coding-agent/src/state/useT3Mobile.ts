import { readerDiscussion } from '@lib/app-platform';
import { withPageContext } from '../domain/workspaceTabs/pageContext';
import { pageContext } from './pageContextStore';
import type { CheckoutRow } from '../domain/workspaceCatalog';
import { Logger } from '@lib/logging';
import { useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { RcaUnavailable, WorktreeMissing, resumeCommand, type T3ComposerEntry, type T3Effort } from '../domain/t3Mobile';
import type { T3Conversation, T3MobilePort } from '../domain/t3Mobile';
import { createT3ConversationStore } from './t3ConversationStore';
import { useSavedPair, useT3Catalog, useT3Home } from './t3MobileQueries';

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

export function useT3Mobile(api: T3MobilePort, hostOpen: boolean, threadId?: string, checkoutId?: string) {
  const { pair, failed: restoreFailed, remember: rememberPair } = useSavedPair(api);
  const homeLoad = useT3Home(api, pair, !threadId && !hostOpen);
  const { query: catalogLoad, replace: replaceCatalog } = useT3Catalog(api, pair, !threadId && hostOpen);
  const conversation = useMemo(() => createT3ConversationStore(api, pair, threadId, checkoutId), [api, pair, threadId, checkoutId]);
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

  async function connect(host: string, code: string, signal: AbortSignal) {
    const saved = await api.pair(host, code, signal);
    if (!signal.aborted) rememberPair(saved);
  }

  async function send() {
    const text = draft.trim();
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
      pending.current = { text, id: api.newId() };
    try {
      const optionCommand = /^\/(model|effort)(?:\s+([^\r\n\u2028\u2029]+))?$/i.exec(draft.trimEnd());
      if (optionCommand && !isPickedSkill) {
        const thread = snapshot?.thread;
        const provider = thread?.modelSelection?.instanceId ?? thread?.providerInstanceId;
        const argument = optionCommand[2]?.trim();
        if (optionCommand[1].toLowerCase() === 'effort') {
          const selection = thread?.modelSelection;
          let failure = argument ? `Could not apply effort ${argument}.` : 'Could not open the effort picker.';
          try {
            const models = selection && await session.models(selection.instanceId);
            if (conversation.snapshot().conversation !== session) return;
            const effort = models?.find(row => row.slug === selection?.model)?.effort;
            if (!effort || !selection) {
              showNotice(failure);
              return;
            }
            if (argument) {
              const name = argument.toLowerCase();
              const choice = effort.choices.find(row => row.slug.toLowerCase() === name || row.name.toLowerCase() === name);
              failure = `Could not apply effort ${choice?.name ?? argument}.`;
              if (!choice) { showNotice(failure); return; }
              await session.setModel(pending.current.id, selection.instanceId, selection.model, { id: effort.id, value: choice.slug });
            } else {
              setEffortPicker({ instance: selection.instanceId, model: selection.model, option: effort });
              setModelPickerOpen(true);
            }
          } catch {
            Logger.warn('coding_agent.t3.effort_command_failed');
            if (conversation.snapshot().conversation === session) showNotice(failure);
            return;
          }
        } else if (!provider) throw new Error('The model picker is unavailable for this chat.');
        else if (argument) {
          const choices = await session.models(provider);
          if (conversation.snapshot().conversation !== session) return;
          const name = argument.toLowerCase();
          const choice = choices.find(row => row.name.toLowerCase() === name || row.slug.toLowerCase() === name);
          await session.setModel(pending.current.id, provider, choice?.slug ?? argument);
        } else {
          setModelPickerOpen(true);
        }
      } else {
        const reader = readerDiscussion.get();
        const prompt = reader ? reader.text + '\n\nFollow-up\n' + text : text;
        await session.send(pending.current.id, withPageContext(prompt, pageContext.get()));
        if (reader && pair && threadId) {
          readerDiscussion.sent(reader, pending.current.id, text, threadId, pair.endpoint);
          conversation.deliverReplies();
        }
        pageContext.clear();
      }
      if (conversation.snapshot().conversation !== session) return;
      setSendError(undefined);
      if (draftText.current === draft) changeDraft('');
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
