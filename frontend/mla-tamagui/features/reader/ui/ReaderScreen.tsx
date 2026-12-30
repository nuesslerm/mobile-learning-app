import { useJournal } from '../state/useJournal';
import { sequence, hasFork } from '../domain/journal';
import { Capture, Sources } from './Capture';
import { useLifetime, useOnUnmount } from '@lib/effects';
import type { IconName } from '@lib/skin';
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
import { Spread } from './Spread';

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
  return (
    <Pressable
      testID={id}
      accessibilityRole="button"
      accessibilityLabel={badge ? label + ', ' + badge + ' unread' : label}
      disabled={disabled}
      accessibilityState={{ selected: active, disabled }}
      onPress={press}
      style={styles.button}
    >
      {icon ? (
        <Icon name={icon} color={disabled ? '#657487' : active ? '#84e6d1' : '#f1f5fc'} size={21} />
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
      {capture && (
        <Capture session={session} close={() => show(false)} reset={() => show(false)} chat={ports.chat} />
      )}
      <View
        style={[styles.actions, { bottom: Math.max(22, insets.bottom), right: Math.max(9, insets.right) }]}
      >
        {capture ? (
          <Action id="ReaderCloseHistory" icon="x" label="Close" press={() => show(false)} />
        ) : (
          <>
            <PlacedText style={styles.hint}>
              {session.paired ? 'Tap + to start a problem →' : ports.source.prompt}
            </PlacedText>
            {!session.paired && (
              <Action id="ReaderConnect" label="Connect RCA" icon="link" press={() => show(true)} />
            )}
            <Action
              id="ReaderStart"
              label="New problem"
              icon="plus"
              press={() => (session.paired ? show(true) : session.sample())}
            />
          </>
        )}
      </View>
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
  const [panel, setPanel] = useState<'sources' | 'capture' | 'history' | 'code' | 'columns' | 'defaults'>();
  const history = !!panel;
  const steps = path ? sequence(path) : [];
  const index = steps.findIndex((s) => s.turn === cursor?.turn);
  const unread = steps.filter((p) => !book.turns[p.turn].seen).length;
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
  function openCapture() {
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
    opacity: reveal.interpolate({ inputRange: [-1, 0, 1], outputRange: [0.2, 1, 0.2] }),
    transform: [{ translateX: Animated.multiply(reveal, -18) }],
  };
  return (
    <View
      style={[styles.screen, expanded && options.side === 'Left' && { flexDirection: 'row-reverse' }]}
      testID="LandscapeReader"
    >
      {answer && (
        <>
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
            accessibilityElementsHidden={!expanded || history}
            importantForAccessibility={expanded && !history ? 'auto' : 'no-hide-descendants'}
          >
            <ExplanationPane
              key={active}
              answer={answer}
              position={anchor?.explanation ?? 0}
              remember={(explanation) => reading.remember({ explanation })}
            />
          </Animated.View>
        </>
      )}
      {(panel === 'code' || panel === 'columns' || panel === 'defaults') && (
        <Settings
          mode={panel}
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
      {panel === 'sources' && <Sources session={session} />}
      {panel === 'capture' && <Capture session={session} close={close} reset={reset} chat={chat} />}
      {!history && !!(session.failed.length || session.jobs.length) && (
        <Pressable onPress={openCapture} accessibilityRole="button" style={styles.status}>
          <PlacedText style={styles.example}>
            {session.failed.length ? 'Could not finish · Retry' : answer?.code ? 'Working…' : 'Reading…'}
          </PlacedText>
        </Pressable>
      )}
      <Animated.View
        onTouchStart={brighten}
        style={[styles.actions, { bottom, right: Math.max(9, insets.right), opacity: history ? 1 : opacity }]}
      >
        {history ? (
          <Action id="ReaderCloseHistory" icon="x" label="Close" press={close} />
        ) : (
          <>
            {expanded && (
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
            )}
            <View style={styles.rail}>
              {reading.state.order.map((name) => {
                const item = actions[name as keyof typeof actions];
                return item && (!expanded || name === 'Code') ? (
                  <Action
                    key={name}
                    id={'ReaderOptions' + name}
                    label={name}
                    icon={item.icon}
                    press={() => setPanel(item.panel)}
                  />
                ) : null;
              })}
              {expanded && (
                <Action id="ReaderSources" icon="image" label="Sources" press={() => setPanel('sources')} />
              )}
              {expanded && !!answer.focusSteps?.length && (
                <Action
                  id="ReaderFocus"
                  label={focused ? 'Show full code' : 'Focus'}
                  active={focused}
                  icon={focused ? 'maximize-2' : 'minimize-2'}
                  press={() => setFocused(!focused)}
                />
              )}
              {expanded && (
                <Action
                  id="ReaderHistory"
                  label="History"
                  badge={unread}
                  icon={cursor && hasFork(book, cursor) ? 'network' : 'clock'}
                  press={() => setPanel('history')}
                />
              )}
              <Action id="ReaderAdd" label="Add" icon="plus" press={openCapture} />
              <Action
                id="ReaderToggle"
                label={expanded ? 'Minimize explanation' : 'Open explanation'}
                badge={expanded ? 0 : unread}
                icon={expanded ? 'chevron-down' : undefined}
                press={toggle}
              />
            </View>
          </>
        )}
      </Animated.View>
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
  screen: { flex: 1, flexDirection: 'row', backgroundColor: '#101520' },
  pane: { flexGrow: 0, flexShrink: 0, width: '50%', backgroundColor: '#151d2b' },
  content: { paddingHorizontal: 9, paddingTop: 10, paddingBottom: 84, gap: 10 },
  question: { color: '#84e6d1', fontWeight: '600', fontSize: 15, lineHeight: 19 },
  answer: { color: '#f1f5fc', fontSize: 15, lineHeight: 20 },
  examples: { backgroundColor: '#202d40', padding: 10, borderRadius: 9, gap: 6 },
  example: { color: '#ffd390', fontSize: 15, lineHeight: 20, fontWeight: '500' },
  takeaway: { color: '#eef3fa', fontSize: 15, fontWeight: '600' },
  detail: { color: '#b7c8df', fontSize: 14, lineHeight: 19 },
  actions: { position: 'absolute', flexDirection: 'row', alignItems: 'flex-end', gap: 8 },
  hidden: { display: 'none' },
  hint: { lineHeight: 44, color: '#b4c3d7', fontSize: 15 },
  navigation: {
    height: 44,
    paddingHorizontal: 10,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
    backgroundColor: '#1c2739ed',
    borderRadius: 22,
    borderWidth: 1,
    borderColor: '#435065',
  },
  position: { color: '#e3eaf6', fontSize: 14, fontVariant: ['tabular-nums'] },
  rail: { borderRadius: 22, backgroundColor: '#1b2432f5' },
  button: {
    width: 44,
    height: 44,
    alignItems: 'center',
    justifyContent: 'center',
    borderRadius: 22,
    backgroundColor: '#1b2432ed',
  },
  symbol: { color: '#84e6d1', fontSize: 22, lineHeight: 28 },
});
