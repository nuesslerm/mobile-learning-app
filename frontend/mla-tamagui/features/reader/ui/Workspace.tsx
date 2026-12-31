import { Animated, Platform, Pressable, ScrollView, StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { PlacedText } from '@lib/skin/ui';

import type { ReaderAnswer } from '../domain/answer';
import { hasFork } from '../domain/journal';
import { Action, type RailProps } from './Action';
import { Capture, Recovery, Sources } from './Capture';
import { Examples } from './Examples';
import { Glass, GlassMenu } from './GlassMenu';
import { History } from './History';
import { Rail } from './Rail';
import { Settings } from './Settings';
import { Spread } from './Spread';
import { useWorkspace, type Answer, type Session, type SettingsPanel, type WorkspaceState } from './useWorkspace';

type RailGroup = RailProps['groups'][number];

function ExplanationPane({
  answer,
  besideRail,
  position,
  remember,
}: {
  answer: ReaderAnswer;
  besideRail: boolean;
  position: number;
  remember: (offset: number) => void;
}) {
  const { question, explanation } = answer;
  const insets = useSafeAreaInsets();
  const inset = besideRail ? 0 : insets.left;
  return (
    <ScrollView
      showsVerticalScrollIndicator={false}
      testID="ReaderExplanation"
      contentOffset={{ x: 0, y: position }}
      scrollEventThrottle={100}
      onScroll={(e) => remember(e.nativeEvent.contentOffset.y)}
      contentContainerStyle={[styles.content, { paddingLeft: 7 + inset }]}
    >
      <PlacedText style={styles.question}>{question}</PlacedText>
      {explanation && (
        <>
          <PlacedText style={styles.answer}>{explanation.answer}</PlacedText>
          {!!explanation.examples.length && <Examples lines={explanation.examples} inset={inset} />}
          <PlacedText style={styles.takeaway}>{explanation.takeaway}</PlacedText>
          <View style={[styles.walkthrough, besideRail && styles.nearActions]}>
            {explanation.walkthrough.map((step) => (
              <PlacedText key={step} style={styles.detail}>
                {step}
              </PlacedText>
            ))}
            <PlacedText style={styles.detail}>{explanation.cost}</PlacedText>
          </View>
        </>
      )}
    </ScrollView>
  );
}

/** Views that stay mounted under a sheet, a menu or a closed pane, out of reach of screen readers. */
function reachable(yes: boolean) {
  return {
    accessibilityElementsHidden: !yes,
    importantForAccessibility: yes ? ('auto' as const) : ('no-hide-descendants' as const),
  };
}

function CodeAndExplanation({ w }: { w: WorkspaceState }) {
  const { session, answer, motion, screen, page, reading, active, expanded, focused } = w;
  const { options, anchor } = reading;
  const free = !w.sheet && !w.quick;
  return (
    <View
      onTouchStart={session.holdRevision}
      style={[styles.workspace, expanded && options.side === 'Left' && { flexDirection: 'row-reverse' }]}
      pointerEvents={free ? 'auto' : 'none'}
      {...reachable(free)}
    >
      <Spread
        key={[active, screen.width, screen.height, expanded, focused, JSON.stringify(options)].join(':')}
        plan={page.plan}
        options={options}
        left={page.left}
        split={expanded}
        font={page.font}
        width={page.width}
        height={screen.height}
        bottom={screen.bottom}
        opacity={motion.opacity}
        brighten={motion.brighten}
        hold={motion.hold}
        show={(fold) =>
          fold === 'imports' ? reading.change({ ...options, imports: 'Shown' }) : w.setFocused(false)
        }
        remember={reading.remember}
        anchor={anchor}
      />
      <Animated.View
        style={[styles.pane, !expanded && styles.hidden, motion.pane]}
        {...reachable(expanded && !w.panel)}
      >
        <ExplanationPane
          key={active}
          answer={answer}
          besideRail={options.side === 'Right'}
          position={anchor?.explanation ?? 0}
          remember={(explanation) => reading.remember({ explanation })}
        />
      </Animated.View>
    </View>
  );
}

function Status({ w }: { w: WorkspaceState }) {
  const { session, answer } = w;
  const failed = !!session.failed.length;
  if (!session.showUpdate && !failed && !session.jobs.length) return null;
  const working = answer.code ? 'Working…' : 'Reading…';
  const label = failed ? 'Could not finish · Retry' : working;
  return (
    <Pressable
      testID="ReaderStatus"
      onPress={session.showUpdate ?? (() => (failed ? w.setPanel('retry') : w.openCapture()))}
      accessibilityRole="button"
      style={styles.status}
    >
      <PlacedText style={styles.example}>{session.showUpdate ? 'View update' : label}</PlacedText>
    </Pressable>
  );
}

const formats = {
  Settings: { icon: 'settings', panel: 'defaults' },
  Code: { icon: 'code', panel: 'code' },
  Columns: { icon: 'book-open', panel: 'columns' },
} as const;

function formatControls({ reading, setPanel }: WorkspaceState): RailGroup {
  return reading.state.order
    .filter((name): name is keyof typeof formats => name in formats)
    .map((name) => {
      const { icon, panel } = formats[name];
      return {
        id: 'ReaderOptions' + name,
        label: name,
        icon,
        menu: panel === 'defaults' ? undefined : panel,
        press: () => setPanel(panel),
      };
    });
}

function explanationControls(w: WorkspaceState): RailGroup {
  const { session, focused, setPanel } = w;
  const { book, cursor } = session;
  const focus: RailGroup = [
    {
      id: 'ReaderFocus',
      label: focused ? 'Show full code' : 'Focus',
      active: focused,
      icon: focused ? 'maximize-2' : 'minimize-2',
      press: () => w.setFocused(!focused),
    },
  ];
  return [
    { id: 'ReaderSources', icon: 'image', label: 'Sources', press: () => setPanel('sources') },
    {
      id: 'ReaderComments',
      icon: 'message-square',
      label: 'Comments and imports',
      menu: 'comments',
      press: () => setPanel('comments'),
    },
    {
      id: 'ReaderHistory',
      label: 'History',
      badge: w.place.unread,
      icon: cursor && hasFork(book, cursor) ? 'network' : 'clock',
      press: () => setPanel('history'),
    },
    ...(w.focusable ? focus : []),
    { id: 'ReaderToggle', label: 'Minimize explanation', icon: 'chevron-down', press: w.toggle },
  ];
}

function explanationLabel({ replies, unread }: WorkspaceState['place']) {
  if (!replies.length) return 'Open explanation';
  return unread === 1 ? 'Open new answer' : 'Review new answers';
}

function openControls(w: WorkspaceState): RailGroup {
  return [
    { id: 'ReaderAdd', label: 'Add', icon: 'plus', menu: 'add', press: () => w.setPanel('add') },
    { id: 'ReaderToggle', label: explanationLabel(w.place), badge: w.place.unread, press: w.toggle },
  ];
}

function Navigation({ w }: { w: WorkspaceState }) {
  const { steps, index } = w.place;
  return (
    <Glass>
      <View style={styles.navigation}>
        <Action
          id="ReaderPrevious"
          icon="chevron-left"
          label="Previous question"
          disabled={index <= 0}
          press={() => w.go(index - 1)}
        />
        <PlacedText style={styles.position}>
          {index + 1} / {steps.length}
        </PlacedText>
        <Action
          id="ReaderNext"
          icon="chevron-right"
          label="Next question"
          disabled={index === steps.length - 1}
          press={() => w.go(index + 1)}
        />
      </View>
    </Glass>
  );
}

function Controls({ w }: { w: WorkspaceState }) {
  const { panel, quick, expanded, motion, screen, reading } = w;
  const { bottom, right } = screen;
  return (
    <Animated.View
      onTouchStart={motion.hold}
      onTouchEnd={motion.brighten}
      onTouchCancel={motion.brighten}
      {...reachable(!panel)}
      pointerEvents={panel ? 'none' : 'auto'}
      style={[
        styles.actions,
        { bottom, right, opacity: quick ? 1 : motion.opacity },
        panel && styles.hidden,
      ]}
    >
      {expanded && !quick && <Navigation w={w} />}
      <Rail
        key={expanded ? 'explanation' : 'code'}
        quick={quick}
        show={w.showQuick}
        options={reading.options}
        counts={w.page.plan.available}
        change={reading.change}
        capture={w.openCapture}
        groups={expanded ? [explanationControls(w)] : [formatControls(w), openControls(w)]}
      />
    </Animated.View>
  );
}

/** How far a settings menu sits above the rail's button that opened it. */
function settingsOffset(mode: SettingsPanel, focusable: boolean, order: readonly string[]) {
  if (mode === 'comments') return focusable ? 156 : 112;
  return 124 + (2 - order.indexOf(mode === 'columns' ? 'Columns' : 'Code')) * 44;
}

function ReadingSettings({ w, mode }: { w: WorkspaceState; mode: SettingsPanel }) {
  const { reading, screen, session } = w;
  const { order, preset } = reading.state;
  const defaults = mode === 'defaults';
  const known = () =>
    Object.values(session.book.turns).flatMap((t) => [
      t.id + '-base',
      ...(t.alternatives ?? []).map((a) => t.id + '-' + a.id),
    ]);
  return (
    <Settings
      mode={mode}
      right={screen.right}
      bottom={screen.bottom + settingsOffset(mode, w.focusable, order)}
      close={w.close}
      options={defaults ? preset : reading.options}
      counts={w.page.plan.available}
      change={(next) => (defaults ? reading.preset(next, known()) : reading.change(next))}
      order={order}
      reorder={(next) => reading.update({ order: next })}
    />
  );
}

function AddMenu({ w }: { w: WorkspaceState }) {
  return (
    <GlassMenu height={104} bottom={w.screen.bottom + 52} right={w.screen.right} close={w.close}>
      <View style={styles.add}>
        {(['new', 'fork'] as const).map((next, i) => (
          <Pressable
            key={next}
            testID={'ReaderMode-' + next}
            accessibilityRole="button"
            accessibilityHint={
              i ? 'Branch from the selected answer' : 'Start without the previous code or screenshots'
            }
            onPress={() => w.openCapture(next)}
            style={({ pressed }) => [styles.choice, pressed && styles.pressed]}
          >
            <PlacedText style={styles.mark}>{i ? '?' : '+'}</PlacedText>
            <PlacedText style={[styles.choiceTitle, !!i && styles.separator]}>
              {i ? 'New question' : 'New problem'}
            </PlacedText>
          </Pressable>
        ))}
      </View>
    </GlassMenu>
  );
}

function OpenPanel({ w, chat }: { w: WorkspaceState; chat?: (thread?: string) => void }) {
  const { session, panel, close, screen } = w;
  switch (panel) {
    case undefined:
      return null;
    case 'history':
      return (
        <History
          book={session.book}
          select={(id, pos) => {
            session.select(id, pos);
            close();
          }}
        />
      );
    case 'sources':
      return <Sources session={session} add={() => w.openCapture()} />;
    case 'add':
      return <AddMenu w={w} />;
    case 'retry':
      return <Recovery session={session} close={close} />;
    case 'capture':
      return (
        <Capture
          session={session}
          pseudo={w.reading.options.language === 'Pseudocode'}
          mode={w.mode}
          close={close}
          reset={w.expand}
          chat={chat}
          bottom={Platform.OS === 'ios' ? screen.bottom : screen.bottom + 67}
          right={screen.right}
        />
      );
    default:
      return <ReadingSettings w={w} mode={panel} />;
  }
}

export function Workspace({
  session,
  answer,
  chat,
}: {
  session: Session;
  answer: Answer;
  chat?: (thread?: string) => void;
}) {
  const w = useWorkspace(session, answer);
  const { panel, quick, screen } = w;
  return (
    <View style={styles.screen} testID="LandscapeReader">
      <CodeAndExplanation w={w} />
      {!panel && !quick && <Status w={w} />}
      {quick && (
        <Pressable
          testID="ReaderDismissQuick"
          accessibilityLabel="Dismiss menu"
          accessibilityRole="button"
          onPress={() => w.showQuick()}
          style={StyleSheet.absoluteFill}
        />
      )}
      <Controls w={w} />
      <OpenPanel w={w} chat={chat} />
      {w.sheet && (
        <View style={[styles.actions, { right: screen.right, bottom: screen.bottom }]}>
          <Glass>
            <Action id="ReaderCloseHistory" icon="x" label="Close" press={w.close} />
          </Glass>
        </View>
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  status: {
    position: 'absolute',
    bottom: 22,
    left: 52,
    backgroundColor: '#243245',
    minHeight: 44,
    borderRadius: 20,
    paddingHorizontal: 14,
    justifyContent: 'center',
  },
  workspace: { flex: 1, flexDirection: 'row' },
  screen: { flex: 1, flexDirection: 'row', backgroundColor: '#11151f' },
  pane: {
    flexGrow: 0,
    flexShrink: 0,
    width: '50%',
    backgroundColor: '#191f2b',
  },
  content: {
    paddingLeft: 7,
    paddingRight: 12,
    paddingTop: 12,
    paddingBottom: 84,
    gap: 8,
  },
  question: {
    color: '#84e6d1',
    fontWeight: '600',
    fontSize: 14,
    lineHeight: 18,
  },
  answer: { color: '#f1f5fc', fontSize: 15, lineHeight: 20 },
  example: {
    color: '#ffd390',
    fontSize: 15,
    lineHeight: 20,
    fontWeight: '500',
  },
  takeaway: { color: '#eef3fa', fontSize: 15, fontWeight: '600' },
  walkthrough: { gap: 8 },
  nearActions: { paddingRight: 48 },
  detail: { color: '#d9e3f2', fontSize: 14, lineHeight: 19 },
  actions: {
    position: 'absolute',
    flexDirection: 'row',
    alignItems: 'flex-end',
    gap: 8,
  },
  hidden: { display: 'none' },
  navigation: { flexDirection: 'row', alignItems: 'center' },
  position: {
    color: '#e3eaf6',
    fontSize: 13,
    minWidth: 40,
    textAlign: 'center',
    fontVariant: ['tabular-nums'],
  },
  pressed: { backgroundColor: '#ffffff20' },
  add: { flex: 1, justifyContent: 'center' },
  choice: {
    flexDirection: 'row',
    alignItems: 'center',
    minHeight: 44,
    paddingRight: 10,
  },
  choiceTitle: {
    flex: 1,
    color: '#f2f7ff',
    fontWeight: '500',
    fontSize: 15,
    lineHeight: 44,
  },
  mark: {
    textAlign: 'center',
    width: 46,
    color: '#84e6d1',
    fontWeight: '600',
    fontSize: 19,
  },
  separator: {
    borderTopColor: '#445263',
    borderTopWidth: StyleSheet.hairlineWidth,
  },
});
