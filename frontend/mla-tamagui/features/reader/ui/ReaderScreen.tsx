import { useJournal } from '../state/useJournal';
import { sequence, hasFork } from '../domain/journal';
import Svg, { Circle, Path } from 'react-native-svg';
import { Capture, Sources } from './Capture';
import { useLifetime, useOnUnmount } from '@lib/effects';
import type { IconName } from '@lib/skin';
import { Icon, PlacedText, useReducedMotion } from '@lib/skin/ui';
import { useState } from 'react';
import {
  Animated,
  Image,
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
import { Spread } from './Spread';

import { Glass, GlassMenu } from './GlassMenu';
import codeIcon from './assets/CodeView.png';
import settingsIcon from './assets/Settings.png';
import columnsIcon from './assets/Columns.png';
import clockIcon from './assets/History.png';
import { History } from './History';

function ExplanationPane({
  answer,
  position,
  remember,
}: {
  answer: ReaderAnswer;
  position: number;
  remember: (offset: number) => void;
}) {
  const { question, explanation } = answer;
  return (
    <ScrollView
      showsVerticalScrollIndicator={false}
      testID="ReaderExplanation"
      contentOffset={{ x: 0, y: position }}
      scrollEventThrottle={100}
      onScroll={(e) => remember(e.nativeEvent.contentOffset.y)}
      contentContainerStyle={styles.content}
    >
      <PlacedText style={styles.question}>{question}</PlacedText>
      {explanation && (
        <>
          <PlacedText style={styles.answer}>{explanation.answer}</PlacedText>
          <View style={styles.examples}>
            {explanation.examples.map((example) => (
              <PlacedText key={example} style={styles.example}>
                {example}
              </PlacedText>
            ))}
          </View>
          <PlacedText style={styles.takeaway}>{explanation.takeaway}</PlacedText>
          {explanation.walkthrough.map((step) => (
            <PlacedText key={step} style={styles.detail}>
              {step}
            </PlacedText>
          ))}
          <PlacedText style={styles.detail}>{explanation.cost}</PlacedText>
        </>
      )}
    </ScrollView>
  );
}

const artwork: Partial<Record<IconName, number | string>> = {
  code: codeIcon,
  settings: settingsIcon,
  'book-open': columnsIcon,
  clock: clockIcon,
};

function Action({
  id,
  label,
  icon,
  press,
  active,
  badge,
  disabled,
}: {
  badge?: number;
  disabled?: boolean;
  id: string;
  label: string;
  icon?: IconName;
  press: () => void;
  active?: boolean;
}) {
  const source = icon && artwork[icon];
  const size = icon === 'clock' ? 22 : 24;
  return (
    <Pressable
      testID={id}
      accessibilityRole="button"
      accessibilityLabel={badge ? label + ', ' + badge + ' unread' : label}
      disabled={disabled}
      accessibilityState={{ selected: active, disabled }}
      onPress={press}
      style={({ pressed }) => [styles.button, pressed && styles.pressed]}
    >
      {source ? (
        <Image
          source={typeof source === 'string' ? { uri: source } : source}
          style={{ width: size, height: size }}
        />
      ) : icon === 'network' ? (
        <Svg width={22} height={22} viewBox="0 0 24 24" fill="none" stroke="#84e6d1" strokeWidth={2}>
          <Path d="M5 8v1a3 3 0 003 3h8a3 3 0 003-3V8M12 12v4" />
          <Circle cx={5} cy={5} r={3} />
          <Circle cx={19} cy={5} r={3} />
          <Circle cx={12} cy={19} r={3} />
        </Svg>
      ) : icon ? (
        <Icon
          name={icon}
          color={disabled ? '#657487' : active || icon === 'plus' ? '#84e6d1' : '#f1f5fc'}
          size={21}
        />
      ) : (
        <PlacedText style={styles.symbol}>?</PlacedText>
      )}
      {!!badge && <PlacedText style={styles.badge}>{badge}</PlacedText>}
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
      {capture ? (
        <Capture
          right={Math.max(8, insets.right - insets.left)}
          bottom={Math.max(22, insets.bottom) + 22}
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
  chat?: () => void;
}) {
  const { book, path, cursor } = session;
  const [panel, setPanel] = useState<
    'sources' | 'capture' | 'add' | 'history' | 'code' | 'columns' | 'defaults' | 'comments'
  >();
  const [mode, setMode] = useState<'new' | 'fork' | 'continue'>('continue');
  const sheet = panel === 'history' || panel === 'sources' || panel === 'defaults';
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
  const setFocused = (focus: boolean) => reading.update({ focus });
  const dims = useWindowDimensions();
  const width = dims.width || 844,
    height = dims.height || 390;

  const reduced = useReducedMotion();
  const [opacity] = useState(() => new Animated.Value(1));
  const [reveal] = useState(() => new Animated.Value(0));
  function brighten() {
    opacity.setValue(1);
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
  const focusable = !!answer.focusSteps?.length;

  const sections = answer?.code ?? [];
  const { options, anchor } = reading;
  const left = expanded && options.side === 'Left' ? 4 : Math.max(14, insets.left);
  const font = Number(options.size) * (dims.fontScale || 1);
  const rows = rowsFor(
    sections,
    options,
    focused && answer?.focusSteps?.length ? answer.focusSteps : undefined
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
          style={[styles.workspace, expanded && options.side === 'Left' && { flexDirection: 'row-reverse' }]}
          pointerEvents={sheet ? 'none' : 'auto'}
          accessibilityElementsHidden={sheet}
          importantForAccessibility={sheet ? 'no-hide-descendants' : 'auto'}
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
              position={anchor?.explanation ?? 0}
              remember={(explanation) => reading.remember({ explanation })}
            />
          </Animated.View>
        </View>
      )}
      {!panel && !!(session.failed.length || session.jobs.length) && (
        <Pressable
          testID="ReaderStatus"
          onPress={() => openCapture()}
          accessibilityRole="button"
          style={styles.status}
        >
          <PlacedText style={styles.example}>
            {session.failed.length ? 'Could not finish · Retry' : answer?.code ? 'Working…' : 'Reading…'}
          </PlacedText>
        </Pressable>
      )}
      <Animated.View
        onTouchStart={brighten}
        accessibilityElementsHidden={!!panel}
        importantForAccessibility={panel ? 'no-hide-descendants' : 'auto'}
        pointerEvents={panel ? 'none' : 'auto'}
        style={[styles.actions, { bottom, right, opacity }, panel && styles.hidden]}
      >
        {expanded ? (
          <>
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
            <Glass>
              <Action id="ReaderSources" icon="image" label="Sources" press={() => setPanel('sources')} />
              <Action
                id="ReaderComments"
                icon="message-square"
                label="Comments and imports"
                press={() => setPanel('comments')}
              />
              <Action
                id="ReaderHistory"
                label="History"
                badge={unread}
                icon={cursor && hasFork(book, cursor) ? 'network' : 'clock'}
                press={() => setPanel('history')}
              />
              {focusable && (
                <Action
                  id="ReaderFocus"
                  label={focused ? 'Show full code' : 'Focus'}
                  active={focused}
                  icon={focused ? 'maximize-2' : 'minimize-2'}
                  press={() => setFocused(!focused)}
                />
              )}
              <Action id="ReaderToggle" label="Minimize explanation" icon="chevron-down" press={toggle} />
            </Glass>
          </>
        ) : (
          <View style={styles.stack}>
            <Glass>
              {reading.state.order.map((name) => {
                const item = actions[name as keyof typeof actions];
                return (
                  item && (
                    <Action
                      key={name}
                      id={'ReaderOptions' + name}
                      label={name}
                      icon={item.icon}
                      press={() => setPanel(item.panel)}
                    />
                  )
                );
              })}
            </Glass>
            <Glass>
              <Action id="ReaderAdd" label="Add" icon="plus" press={() => setPanel('add')} />
              <Action
                id="ReaderToggle"
                label={
                  replies.length
                    ? unread === 1
                      ? 'Open new answer'
                      : 'Review new answers'
                    : 'Open explanation'
                }
                badge={unread}
                press={toggle}
              />
            </Glass>
          </View>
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
        <GlassMenu height={104} bottom={bottom + 52} right={right} close={close}>
          <View style={styles.add}>
            {(['new', 'fork'] as const).map((next, i) => (
              <Pressable
                key={next}
                testID={'ReaderMode-' + next}
                accessibilityRole="button"
                accessibilityHint={
                  i ? 'Branch from the selected answer' : 'Start without the previous code or screenshots'
                }
                onPress={() => openCapture(next)}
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
      )}
      {panel === 'capture' && (
        <Capture
          session={session}
          mode={mode}
          close={close}
          reset={reset}
          chat={chat}
          bottom={bottom + 67}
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
  badge: {
    position: 'absolute',
    right: 0,
    top: 0,
    borderRadius: 10,
    paddingHorizontal: 5,
    color: '#101520',
    backgroundColor: '#84e6d1',
    fontSize: 12,
    overflow: 'hidden',
  },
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
    fontSize: 15,
    lineHeight: 19,
  },
  answer: { color: '#f1f5fc', fontSize: 15, lineHeight: 20 },
  examples: {
    backgroundColor: '#202d40',
    padding: 10,
    borderRadius: 9,
    gap: 6,
  },
  example: {
    color: '#ffd390',
    fontSize: 15,
    lineHeight: 20,
    fontWeight: '500',
  },
  takeaway: { color: '#eef3fa', fontSize: 15, fontWeight: '600' },
  detail: { color: '#b7c8df', fontSize: 14, lineHeight: 19 },
  actions: {
    position: 'absolute',
    flexDirection: 'row',
    alignItems: 'flex-end',
    gap: 8,
  },
  hidden: { display: 'none' },
  hint: { lineHeight: 44, color: '#b4c3d7', fontSize: 16, marginRight: 12 },
  navigation: { flexDirection: 'row', alignItems: 'center' },
  position: {
    color: '#e3eaf6',
    fontSize: 13,
    minWidth: 40,
    textAlign: 'center',
    fontVariant: ['tabular-nums'],
  },
  stack: { gap: 8 },
  button: {
    width: 44,
    height: 44,
    alignItems: 'center',
    justifyContent: 'center',
    borderRadius: 22,
  },
  pressed: { backgroundColor: '#ffffff20' },
  symbol: { color: '#f1f5fc', fontSize: 19, fontWeight: '600' },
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
