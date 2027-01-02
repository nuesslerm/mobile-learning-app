import { useSkin } from '../../SkinContext';
import type { ComposerSuggestions } from '../../../ports/ChatComponents';
import type { ShowcaseState } from '../catalog';
import { stateItem } from '../stateItem';

const noop = () => undefined;
const copied = async () => true;

/** The top inset of the phone the screens are drawn at: the header pads itself by it. */
const STATUS_BAR = 59;
const PLACEHOLDER = 'Ask anything, @ to mention files, / for commands';
const ANSWER = 'Ready to review.';
const QUESTION = 'Why is the resume test flaky?';
// Two lines, so the design library's bubble wraps text that is typed into it.
const LONG_ANSWER = 'Ready to review. The resume test now waits for the stored position before it asserts.';
const LONG_QUESTION = 'Why is the resume test flaky when the app returns from the background?';
const DRAFT = 'Looks right. Ship it';
// The composer offers its add control only when it has suggestions to add.
const NO_SUGGESTIONS: ComposerSuggestions = { files: async () => [], catalog: async () => [] };

function SessionHeaderConnected() {
  const skin = useSkin();
  return (
    <skin.SessionHeader
      workspace="Mobile checkout"
      title="Review the changed files"
      branch="review"
      directory="/fixture/mobile"
      connected
      tabCount={1}
      topInset={STATUS_BAR}
      onBack={noop}
      onReconnect={noop}
      onShowTabs={noop}
      onNewTab={noop}
      onOpenSourceControl={noop}
      onOpenTextSettings={noop}
    />
  );
}

export const SessionHeaderItem = stateItem({ id: 'session-header', group: 'coding-agent', title: 'SessionHeader' }, [
  { id: 'connected', Component: SessionHeaderConnected, width: 'fill' },
]);

function MessageBubbleAssistant() {
  const skin = useSkin();
  return (
    <skin.MessageBubble role="assistant" footer={<skin.ChatMessageMeta onCopy={copied} />}>
      <skin.ChatMessageText tone="assistant" allowCodeWrap copyCode={copied} text={LONG_ANSWER} />
    </skin.MessageBubble>
  );
}

function MessageBubbleUser() {
  const skin = useSkin();
  return (
    <skin.MessageBubble role="user" footer={<skin.ChatMessageMeta onCopy={copied} />}>
      <skin.ChatMessageText tone="user" allowCodeWrap copyCode={copied} text={LONG_QUESTION} />
    </skin.MessageBubble>
  );
}

export const MessageBubbleItem = stateItem({ id: 'message-bubble', group: 'coding-agent', title: 'MessageBubble' }, [
  { id: 'assistant', Component: MessageBubbleAssistant, width: 'fill' },
  { id: 'user', Component: MessageBubbleUser, width: 'fill' },
]);

function ChatMessageTextAssistant() {
  const skin = useSkin();
  return <skin.ChatMessageText tone="assistant" text={ANSWER} />;
}

function ChatMessageTextUser() {
  const skin = useSkin();
  return <skin.ChatMessageText tone="user" text={QUESTION} />;
}

export const ChatMessageTextItem = stateItem({ id: 'chat-message-text', group: 'coding-agent', title: 'ChatMessageText' }, [
  { id: 'assistant', Component: ChatMessageTextAssistant },
  { id: 'user', Component: ChatMessageTextUser },
]);

function ChatMessageMetaCopy() {
  const skin = useSkin();
  return <skin.ChatMessageMeta onCopy={copied} />;
}

function ChatMessageMetaWithTime() {
  const skin = useSkin();
  return <skin.ChatMessageMeta time="09:41" accessibleTime="9:41 AM" onCopy={copied} />;
}

export const ChatMessageMetaItem = stateItem({ id: 'chat-message-meta', group: 'coding-agent', title: 'ChatMessageMeta' }, [
  { id: 'copy', Component: ChatMessageMetaCopy },
  { id: 'with-time', Component: ChatMessageMetaWithTime },
]);

function Composer({ value }: { value: string }) {
  const skin = useSkin();
  return (
    <skin.Composer
      suggestions={NO_SUGGESTIONS}
      value={value}
      placeholder={PLACEHOLDER}
      sendLabel="Send message"
      canSend={value.length > 0}
      onChangeText={noop}
      onSend={noop}
    />
  );
}

export const COMPOSER_STATES: readonly ShowcaseState[] = [
  { id: 'empty', Component: () => <Composer value="" />, width: 'fill' },
  { id: 'draft', Component: () => <Composer value={DRAFT} />, width: 'fill' },
];

function ComposerAddButtonDefault() {
  const skin = useSkin();
  return <skin.ComposerAddButton onSelect={noop} onDismiss={noop} />;
}

export const ComposerAddButtonItem = stateItem({ id: 'composer-add-button', group: 'coding-agent', title: 'ComposerAddButton' }, [
  { id: 'default', Component: ComposerAddButtonDefault },
]);

function ComposerSendButton({ canSend }: { canSend: boolean }) {
  const skin = useSkin();
  return <skin.ComposerSendButton label="Send message" canSend={canSend} onPress={noop} />;
}

export const ComposerSendButtonItem = stateItem({ id: 'composer-send-button', group: 'coding-agent', title: 'ComposerSendButton' }, [
  { id: 'disabled', Component: () => <ComposerSendButton canSend={false} /> },
  { id: 'ready', Component: () => <ComposerSendButton canSend /> },
]);
