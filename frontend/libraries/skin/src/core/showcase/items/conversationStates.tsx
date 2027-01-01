import type { ComposerOptionsProps, ComposerSuggestion, ComposerSuggestions } from '../../../ports/ChatComponents';
import { SkinGalleryQueries } from '../../di/SkinGalleryQueries';
import { useSkin } from '../../SkinContext';
import { useSkinTheme } from '../../SkinThemeContext';
import { pageItem, stateItem } from '../stateItem';
import { fill, states } from './basicStates';
import { OVERLAY, useOpened } from './overlayStates';
import { ScreenSpecimen } from './screenSpecimen';

const noop = () => undefined;
const resolved = async () => undefined;
const copied = async () => true;

const QUESTION = 'Why is the resume test flaky?';
const ANSWER = 'The test reads the stream while it is still flushing.\n\n```ts\nawait vi.waitFor(() =>\n  expect(rows).toHaveLength(3))\n```';
const ACTIVITY = 'Read 3 files · Ran pnpm test';

function Activity({ working = false, defaultOpen }: { working?: boolean; defaultOpen?: boolean }) {
  const skin = useSkin();
  return (
    <skin.ChatToolActivity
      summary={working ? 'Reading src/feed/ThreadFeed.tsx' : ACTIVITY}
      working={working}
      defaultOpen={defaultOpen}
      rows={[
        { id: 'read', name: 'Read', input: 'src/feed/ThreadFeed.tsx', output: '170 lines', status: 'completed' },
        { id: 'test', name: 'Bash', input: 'pnpm test resume', output: '1 failed', status: 'failed' },
      ]}
    />
  );
}

export const ChatToolActivityItem = stateItem(
  { id: 'chat-tool-activity', group: 'coding-agent', title: 'ChatToolActivity' },
  fill(states<{ working?: boolean; defaultOpen?: boolean }>(Activity, [{ id: 'finished' }, { id: 'working', working: true }, { id: 'opened', defaultOpen: true }])),
);

function ChatSurfaceConversation() {
  const skin = useSkin();
  return (
    <ScreenSpecimen>
      <skin.ChatSurface>
        <skin.MessageBubble role="user" footer={<skin.ChatMessageMeta onCopy={copied} />}>
          <skin.ChatMessageText tone="user" text={QUESTION} />
        </skin.MessageBubble>
        <skin.MessageBubble role="assistant" footer={<skin.ChatMessageMeta onCopy={copied} />}>
          <Activity />
          <skin.ChatMessageText tone="assistant" text={ANSWER} copyCode={copied} />
        </skin.MessageBubble>
      </skin.ChatSurface>
    </ScreenSpecimen>
  );
}

export const ChatSurfaceItem = pageItem({ id: 'chat-surface', group: 'coding-agent', title: 'ChatSurface' }, [{ id: 'conversation', Component: ChatSurfaceConversation }]);

/** A picture that needs no file: three bars in the skin's own colours. */
function usePicture(): string {
  const { colors } = useSkinTheme();
  const bars = [colors.textMuted, colors.textSecondary, colors.textPrimary].map((color, at) => `<rect x="${60 + at * 80}" y="${120 - at * 40}" width="40" height="${80 + at * 40}" fill="${color}"/>`);
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="320" height="240" viewBox="0 0 320 240"><rect width="320" height="240" fill="${colors.bgGroup}"/>${bars.join('')}</svg>`)}`;
}

function ChatImageLoaded() {
  const skin = useSkin();
  return <skin.ChatImage label="chart.png" uri={usePicture()} onOpen={noop} />;
}

function ChatImageWaiting() {
  const skin = useSkin();
  return <skin.ChatImage label="chart.png" onOpen={noop} />;
}

function ChatImageUnavailable() {
  const skin = useSkin();
  return <skin.ChatImage label="chart.png" unavailable onOpen={noop} />;
}

export const ChatImageItem = stateItem({ id: 'chat-image', group: 'coding-agent', title: 'ChatImage' }, [
  { id: 'loaded', Component: ChatImageLoaded },
  { id: 'waiting', Component: ChatImageWaiting },
  { id: 'unavailable', Component: ChatImageUnavailable },
]);

function ChatImageViewerOpen() {
  const skin = useSkin();
  const uri = usePicture();
  const [open, setOpen] = useOpened();
  if (!open) return null;
  return (
    <skin.ChatImageViewer
      label="chart.png"
      uri={uri}
      topInset={59}
      rightInset={0}
      bottomInset={34}
      actions={{ copy: resolved, save: resolved, share: resolved }}
      onClose={() => setOpen(false)}
      testID={OVERLAY}
    />
  );
}

export const ChatImageViewerItem = pageItem({ id: 'chat-image-viewer', group: 'coding-agent', title: 'ChatImageViewer' }, [{ id: 'open', Component: ChatImageViewerOpen }]);

function ChatTextPreviewDefault() {
  const skin = useSkin();
  return <skin.ChatTextPreview question={QUESTION} activity={ACTIVITY} answer={ANSWER} copyCode={copied} />;
}

export const ChatTextPreviewItem = stateItem({ id: 'chat-text-preview', group: 'coding-agent', title: 'ChatTextPreview' }, [
  { id: 'default', Component: ChatTextPreviewDefault, width: 'fill' },
]);

function ChatSizeControlDefault() {
  const skin = useSkin();
  return <skin.ChatSizeControl label="Text size" />;
}

export const ChatSizeControlItem = stateItem({ id: 'chat-size-control', group: 'coding-agent', title: 'ChatSizeControl' }, [
  { id: 'default', Component: ChatSizeControlDefault, width: 'fill' },
]);

function Spacing({ label }: { label?: boolean }) {
  const skin = useSkin();
  return <skin.ChatSpacingControl label={label} />;
}

export const ChatSpacingControlItem = stateItem(
  { id: 'chat-spacing-control', group: 'coding-agent', title: 'ChatSpacingControl' },
  fill(states<{ label?: boolean }>(Spacing, [{ id: 'default' }, { id: 'labelled', label: true }])),
);

const COMMANDS: readonly ComposerSuggestion[] = [
  { kind: 'command', token: '/review', description: 'Review the current diff' },
  { kind: 'command', token: '/compact', description: 'Shorten the conversation' },
];
const SKILLS: readonly ComposerSuggestion[] = [{ kind: 'skill', token: '/simplify', description: 'Simplify recent changes', hint: 'skill' }];
const FILES: readonly ComposerSuggestion[] = [
  { kind: 'file', token: 'src/feed/ThreadFeed.tsx' },
  { kind: 'file', token: 'src/feed/resume.test.ts' },
];
const SOURCE: ComposerSuggestions = { commands: COMMANDS, files: async () => FILES, catalog: async () => SKILLS };

type Suggesting = { sigil: string; kind: ComposerSuggestion['kind'] | null };

function Suggestions(props: Suggesting) {
  const skin = useSkin();
  return (
    <SkinGalleryQueries>
      <skin.ComposerSuggestionList {...props} source={SOURCE} query="" onPick={noop} />
    </SkinGalleryQueries>
  );
}

export const ComposerSuggestionListItem = stateItem(
  { id: 'composer-suggestion-list', group: 'coding-agent', title: 'ComposerSuggestionList' },
  fill(
    states<Suggesting>(Suggestions, [
      { id: 'commands-and-skills', sigil: '/', kind: null },
      { id: 'files', sigil: '@', kind: 'file' },
    ]),
  ),
);

const MODELS = async () => [
  { slug: 'default', name: 'Default' },
  { slug: 'sonnet', name: 'Sonnet' },
  { slug: 'opus', name: 'Opus' },
];
const EFFORT: ComposerOptionsProps['effort'] = {
  choices: [
    { slug: 'low', name: 'Low' },
    { slug: 'high', name: 'High' },
  ],
  current: 'high',
  select: resolved,
};

function optionsState(visible: boolean, effort?: ComposerOptionsProps['effort']) {
  return function ComposerOptionsState() {
    const skin = useSkin();
    const [open, setOpen] = useOpened(visible);
    return (
      <SkinGalleryQueries>
        <ScreenSpecimen marked={!visible} padded>
          <skin.ComposerOptions
            visible={open}
            onVisibleChange={setOpen}
            provider="Claude"
            selectedModel="sonnet"
            permission="approval-required"
            permissions={[
              { slug: 'approval-required', name: 'Ask before edits' },
              { slug: 'auto-accept-edits', name: 'Edit automatically' },
            ]}
            effort={effort}
            loadModels={MODELS}
            setModel={resolved}
            setPermission={resolved}
            testID={OVERLAY}
          />
        </ScreenSpecimen>
      </SkinGalleryQueries>
    );
  };
}

export const ComposerOptionsItem = pageItem({ id: 'composer-options', group: 'coding-agent', title: 'ComposerOptions' }, [
  { id: 'closed', Component: optionsState(false) },
  { id: 'models', Component: optionsState(true) },
  { id: 'effort', Component: optionsState(true, EFFORT) },
]);
