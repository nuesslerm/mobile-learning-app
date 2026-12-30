import { useJournal } from '../state/useJournal';
import { sequence, hasFork } from '../domain/journal';
import { Capture, Recovery, Sources } from './Capture';
import { useLifetime, useOnUnmount } from '@lib/effects';
import { Icon, PlacedText, useReducedMotion } from '@lib/skin/ui';
import { useState } from 'react';
import {
  Animated,
  useWindowDimensions,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  View,
} from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import type { ReaderPorts } from '../domain/ports';
import type { ReaderAnswer } from '../domain/answer';
import { rowsFor, layout } from '../domain/reading';
import { useReading } from '../state/useReading';
import { Settings } from './Settings';
import { Examples } from './Examples';
import { Spread } from './Spread';

import { Glass, GlassMenu } from './GlassMenu';
import { Action, type QuickMenu, type RailProps } from './Action';
import { Rail } from './Rail';
import { History } from './History';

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

function Sending({ session }: { session: Session }) {
  const { delivery } = session;
  const labels = {
    saving: 'Saving…',
    sending: 'Sending…',
    transcribing: 'Transcribing…',
    offline: 'Saved offline',
    retry: 'Could not send · Retry',
  };
  if (!delivery && !session.message) return null;
  return (
    <Pressable
      testID="ReaderDelivery"
      accessibilityRole="button"
      onPress={delivery === 'retry' ? session.retryDelivery : session.dismissMessage}
      style={styles.status}
    >
      <PlacedText style={styles.example}>{delivery ? labels[delivery] : session.message}</PlacedText>
    </Pressable>
  );
}

export function ReaderScreen({ ports }: { ports: ReaderPorts }) {
  const session = useJournal(ports);
  const insets = useSafeAreaInsets();
  const [capture, show] = useState(false);
  if (session.answer) return <Workspace session={session} answer={session.answer} chat={ports.chat} />;
  return (
    <View style={styles.screen} testID="LandscapeReader">
      {!capture && <Sending session={session} />}
      {capture ? (
        <Capture
          right={Math.max(8, insets.right - insets.left)}
          bottom={Math.max(22, insets.bottom) + (Platform.OS === 'ios' ? 0 : 22)}
          session={session}
          close={() => {
            session.dismissMessage();
            show(false);
          }}
          reset={() => show(false)}
          chat={ports.chat}
          mode="new"
        />
      ) : (
        <Pressable
          testID="ReaderStart"
          accessibilityRole="button"
          accessibilityLabel="New problem"
          onPress={() => show(true)}
          style={[
            styles.actions,
            {
              bottom: Math.max(22, insets.bottom),
              right: Math.max(8, insets.right - insets.left),
            },
          ]}
        >
          <PlacedText style={styles.hint}>Tap + to start a new problem →</PlacedText>
          <Glass>
            <View style={styles.button}>
              <Icon name="plus" color="#84e6d1" size={25} />
            </View>
          </Glass>
        </Pressable>
      )}
    </View>
  );
}

type Session = ReturnType<typeof useJournal>;
function Workspace({
  session,
  answer,
  chat,
}: {
  session: Session;
  answer: NonNullable<Session['answer']>;
  chat?: (thread?: string) => void;
}) {
  const { book, path, cursor } = session;
  const [panel, setPanel] = useState<
    'sources' | 'capture' | 'retry' | 'add' | 'history' | 'code' | 'columns' | 'defaults' | 'comments'
  >();
  const [quick, setQuick] = useState<QuickMenu>();
  function showQuick(next?: QuickMenu) {
    setQuick(next);
    brighten();
  }
  const [mode, setMode] = useState<'new' | 'fork' | 'continue'>('continue');
  const sheet = panel === 'history' || panel === 'sources' || panel === 'defaults';
  const blocked = sheet || !!quick;
  const settings = panel === 'code' || panel === 'columns' || panel === 'comments' || panel === 'defaults';
  const steps = path ? sequence(path) : [];
  const index = steps.findIndex((s) => s.turn === cursor?.turn);
  const replies = book.paths.filter(
    (p) =>
      cursor &&
      p.parent?.turn === cursor.turn &&
      p.parent.option === cursor.option &&
      !book.turns[p.local[0]].seen &&
      !steps.some((step) => step.turn === p.local[0])
  );
  const unread = steps.filter((p) => !book.turns[p.turn].seen).length + replies.length;
  function go(to: number) {
    if (path && steps[to]) {
      brighten();
      session.select(path.id, steps[to]);
    }
  }
  function close() {
    if (panel === 'capture') session.dismissMessage();
    setPanel(undefined);
    brighten();
  }
  function reset() {
    setExpanded(true);
  }
  function openCapture(next: typeof mode = 'continue') {
    setMode(next);
    brighten();
    setPanel('capture');
  }
  const [expanded, setExpanded] = useState(true);

  const active = answer ? answer.id + '-' + (cursor?.option ?? 'base') : '';
  const reading = useReading(active);
  const focused = reading.state.focus;
  const setFocused = (focus: boolean) => {
    session.holdRevision();
    reading.update({ focus });
  };
  const dims = useWindowDimensions();
  const width = dims.width || 844,
    height = dims.height || 390;

  const reduced = useReducedMotion();
  const [opacity] = useState(() => new Animated.Value(1));
  const [reveal] = useState(() => new Animated.Value(0));
  function hold() {
    opacity.stopAnimation();
    opacity.setValue(1);
  }
  function brighten() {
    hold();
    Animated.timing(opacity, {
      toValue: 0.1,
      delay: 2000,
      duration: reduced ? 0 : 200,
      useNativeDriver: Platform.OS !== 'web',
      isInteraction: false,
    }).start();
  }
  useLifetime(() => {
    brighten();
  });
  function toggle() {
    session.holdRevision();
    brighten();

    if (!expanded && replies.length === 1 && unread === 1) {
      const reply = replies[0];
      session.select(reply.id, { turn: reply.local[0] });
    } else if (!expanded && replies.length) {
      setPanel('history');
    }
    setExpanded(!expanded);
    reveal.setValue(expanded ? 1 : -1);
    Animated.timing(reveal, {
      toValue: 0,
      duration: reduced ? 0 : 160,
      useNativeDriver: Platform.OS !== 'web',
    }).start();
  }

  useOnUnmount(() => {
    opacity.stopAnimation();
    reveal.stopAnimation();
  });
  const insets = useSafeAreaInsets();
  const bottom = Math.max(22, insets.bottom);
  const right = Math.max(8, insets.right - insets.left);
  const focusable = !!answer.focusSteps?.length &&
    !(reading.options.language === 'Pseudocode' && answer.code?.some((part) => !part.pseudo?.length));

  const sections = answer?.code ?? [];
  const { options, anchor } = reading;
  const left = expanded && options.side === 'Left' ? 4 : Math.max(14, insets.left);
  const font = Number(options.size) * (dims.fontScale || 1);
  const rows = rowsFor(
    sections,
    options,
    focused && focusable ? answer.focusSteps : undefined
  );
  const plan = layout(
    rows,
    { ...options, columns: expanded ? '1' : options.columns },
    expanded ? width / 2 : width,
    height,
    font,
    left
  );
  const actions = {
    Settings: { icon: 'settings', panel: 'defaults' },
    Code: { icon: 'code', panel: 'code' },
    Columns: { icon: 'book-open', panel: 'columns' },
  } as const;

  const rail = {
    quick,
    show: showQuick,
    options,
    counts: plan.available,
    change: reading.change,
    capture: openCapture,
  };
  const formatItems: RailProps['groups'][number] = reading.state.order.flatMap((name) => {
    const item = actions[name as keyof typeof actions];
    return item
      ? [
          {
            id: 'ReaderOptions' + name,
            label: name,
            icon: item.icon,
            menu: item.panel === 'defaults' ? undefined : item.panel,
            press: () => setPanel(item.panel),
          },
        ]
      : [];
  });
  const explanationItems: RailProps['groups'][number] = [
    {
      id: 'ReaderSources',
      icon: 'image',
      label: 'Sources',
      press: () => setPanel('sources'),
    },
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
      badge: unread,
      icon: cursor && hasFork(book, cursor) ? 'network' : 'clock',
      press: () => setPanel('history'),
    },
  ];
  if (focusable)
    explanationItems.push({
      id: 'ReaderFocus',
      label: focused ? 'Show full code' : 'Focus',
      active: focused,
      icon: focused ? 'maximize-2' : 'minimize-2',
      press: () => setFocused(!focused),
    });
  explanationItems.push({
    id: 'ReaderToggle',
    label: 'Minimize explanation',
    icon: 'chevron-down',
    press: toggle,
  });

  const motion = {
    opacity: reveal.interpolate({
      inputRange: [-1, 0, 1],
      outputRange: [0.2, 1, 0.2],
    }),
    transform: [{ translateX: Animated.multiply(reveal, -18) }],
  };
  return (
    <View style={styles.screen} testID="LandscapeReader">
      {answer && (
        <View
          onTouchStart={session.holdRevision}
          style={[styles.workspace, expanded && options.side === 'Left' && { flexDirection: 'row-reverse' }]}
          pointerEvents={blocked ? 'none' : 'auto'}
          accessibilityElementsHidden={blocked}
          importantForAccessibility={blocked ? 'no-hide-descendants' : 'auto'}
        >
          <Spread
            key={[active, width, height, expanded, focused, JSON.stringify(options)].join(':')}
            plan={plan}
            options={options}
            left={left}
            split={expanded}
            font={font}
            width={expanded ? width / 2 : width}
            height={height}
            bottom={bottom}
            opacity={opacity}
            brighten={brighten}
            hold={hold}
            show={(fold) =>
              fold === 'imports' ? reading.change({ ...options, imports: 'Shown' }) : setFocused(false)
            }
            remember={reading.remember}
            anchor={anchor}
          />
          <Animated.View
            style={[styles.pane, !expanded && styles.hidden, motion]}
            accessibilityElementsHidden={!expanded || !!panel}
            importantForAccessibility={expanded && !panel ? 'auto' : 'no-hide-descendants'}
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
      )}
      {!panel && !quick && <Sending session={session} />}
      {!session.delivery && !session.message && !panel && !quick && !!(session.showUpdate || session.failed.length || session.jobs.length) && (
        <Pressable
          testID="ReaderStatus"
          onPress={session.showUpdate ?? (() => session.failed.length ? setPanel('retry') : openCapture())}
          accessibilityRole="button"
          style={styles.status}
        >
          <PlacedText style={styles.example}>
            {session.showUpdate
              ? 'View update'
              : session.failed.length
                ? 'Could not finish · Retry'
                : answer?.code
                  ? 'Working…'
                  : 'Reading…'}
          </PlacedText>
        </Pressable>
      )}
      {quick && (
        <Pressable
          testID="ReaderDismissQuick"
          accessibilityLabel="Dismiss menu"
          accessibilityRole="button"
          onPress={() => showQuick()}
          style={StyleSheet.absoluteFill}
        />
      )}
      <Animated.View
        onTouchStart={hold}
        onTouchEnd={brighten}
        onTouchCancel={brighten}
        accessibilityElementsHidden={!!panel}
        importantForAccessibility={panel ? 'no-hide-descendants' : 'auto'}
        pointerEvents={panel ? 'none' : 'auto'}
        style={[styles.actions, { bottom, right, opacity: quick ? 1 : opacity }, panel && styles.hidden]}
      >
        {expanded ? (
          <>
            {!quick && (
              <Glass>
                <View style={styles.navigation}>
                  <Action
                    id="ReaderPrevious"
                    icon="chevron-left"
                    label="Previous question"
                    disabled={index <= 0}
                    press={() => go(index - 1)}
                  />
                  <PlacedText style={styles.position}>
                    {index + 1} / {steps.length}
                  </PlacedText>
                  <Action
                    id="ReaderNext"
                    icon="chevron-right"
                    label="Next question"
                    disabled={index === steps.length - 1}
                    press={() => go(index + 1)}
                  />
                </View>
              </Glass>
            )}
            <Rail {...rail} groups={[explanationItems]} />
          </>
        ) : (
          <Rail
            {...rail}
            groups={[
              formatItems,
              [
                {
                  id: 'ReaderAdd',
                  label: 'Add',
                  icon: 'plus',
                  menu: 'add',
                  press: () => setPanel('add'),
                },
                {
                  id: 'ReaderToggle',
                  label: replies.length
                    ? unread === 1
                      ? 'Open new answer'
                      : 'Review new answers'
                    : 'Open explanation',
                  badge: unread,
                  press: toggle,
                },
              ],
            ]}
          />
        )}
      </Animated.View>
      {settings && (
        <Settings
          mode={panel}
          right={right}
          bottom={
            bottom +
            (panel === 'comments'
              ? focusable
                ? 156
                : 112
              : 124 + (2 - reading.state.order.indexOf(panel === 'columns' ? 'Columns' : 'Code')) * 44)
          }
          close={close}
          options={panel === 'defaults' ? reading.state.preset : options}
          counts={plan.available}
          change={(next) =>
            panel === 'defaults'
              ? reading.preset(
                  next,
                  Object.values(book.turns).flatMap((t) => [
                    t.id + '-base',
                    ...(t.alternatives ?? []).map((a) => t.id + '-' + a.id),
                  ])
                )
              : reading.change(next)
          }
          order={reading.state.order}
          reorder={(order) => reading.update({ order })}
        />
      )}
      {panel === 'history' && (
        <History
          book={book}
          select={(id, pos) => {
            session.select(id, pos);
            close();
          }}
        />
      )}
      {panel === 'sources' && <Sources session={session} add={() => openCapture()} />}
      {panel === 'add' && (
        <GlassMenu height={154} bottom={bottom + 52} right={right} close={close}>
          <View style={styles.add}>
            {(['new', 'fork', 'continue'] as const).map((next, i) => (
              <Pressable
                key={next}
                testID={'ReaderMode-' + next}
                accessibilityRole="button"
                accessibilityHint={
                  ['Start without the previous code or screenshots', 'Branch from the selected answer', 'Continue from this answer'][i]
                }
                onPress={() => openCapture(next)}
                style={({ pressed }) => [styles.choice, pressed && styles.pressed]}
              >
                <PlacedText style={styles.mark}>{['+', '?', '↳'][i]}</PlacedText>
                <PlacedText style={[styles.choiceTitle, !!i && styles.separator]}>
                  {['New problem', 'New question', 'Follow-up'][i]}
                </PlacedText>
              </Pressable>
            ))}
          </View>
        </GlassMenu>
      )}
      {panel === 'retry' && <Recovery session={session} close={close} />}
      {panel === 'capture' && (
        <Capture
          session={session}
          pseudo={options.language === 'Pseudocode'}
          mode={mode}
          close={close}
          reset={reset}
          chat={chat}
          bottom={Platform.OS === 'ios' ? bottom : bottom + 67}
          right={right}
        />
      )}
      {sheet && (
        <View style={[styles.actions, { right, bottom }]}>
          <Glass>
            <Action id="ReaderCloseHistory" icon="x" label="Close" press={close} />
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
  hint: { lineHeight: 44, color: '#b4c3d7', fontSize: 16, fontWeight: '500', marginRight: 12 },
  navigation: { flexDirection: 'row', alignItems: 'center' },
  position: {
    color: '#e3eaf6',
    fontSize: 13,
    minWidth: 40,
    textAlign: 'center',
    fontVariant: ['tabular-nums'],
  },
  button: {
    width: 44,
    height: 44,
    alignItems: 'center',
    justifyContent: 'center',
    borderRadius: 22,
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
