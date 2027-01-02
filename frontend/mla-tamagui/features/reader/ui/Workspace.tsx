import { ExplanationOffset, ExplanationText } from './ExplanationText';
import { useContext } from 'react';
import { Animated, Platform, Pressable, ScrollView, StyleSheet, View } from 'react-native';
import { PlacedText } from '@lib/skin/ui';

import { settings } from '../domain/reading';
import type { Explanation, ReaderAnswer } from '../domain/answer';
import { cues } from '../domain/presentation';
import { hasFork } from '../domain/journal';
import { Action, type RailProps } from './Action';
import { Capture, Recovery, Sources } from './Capture';
import { AnswerCue, DesignAnswer, EquationButton, ExplanationDetail, FormulaDetail, OpenDiagram } from './Examples';
import { Glass, GlassMenu } from './GlassMenu';
import { History } from './History';
import { Rail } from './Rail';
import { Settings } from './Settings';
import { PaneDivider } from './PaneDivider';
import { Spread } from './Spread';
import { Sending, StatusButton } from './Status';
import {
  useWorkspace,
  type Session,
  type SettingsPanel,
  type WorkspaceState,
} from './useWorkspace';

type RailGroup = RailProps['groups'][number];

function Walkthrough({ explanation, explain }: { explanation: Explanation; explain: () => void }) {
  return (
    <View testID="ReaderWalkthrough" style={styles.walkthrough}>
      {explanation.guide && <ExplanationText style={styles.takeaway}>{explanation.takeaway}</ExplanationText>}
      {explanation.guide && (
        <ExplanationText style={styles.detail}>{explanation.answer.split('\n').slice(1).join('\n')}</ExplanationText>
      )}
      {explanation.guide?.credentials && (
        <ExplanationText style={styles.detail}>{explanation.guide.credentials}</ExplanationText>
      )}
      {explanation.guide &&
        explanation.walkthrough.map((step, index) => (
          <ExplanationText key={index} style={styles.detail}>
            {step}
          </ExplanationText>
        ))}
      {explanation.diagram && <ExplanationText style={styles.detailsHeading}>How it works</ExplanationText>}
      {explanation.diagram && (
        <ExplanationText style={styles.detail}>{explanation.formula?.cue || explanation.answer}</ExplanationText>
      )}
      <ExplanationText style={styles.detail}>{explanation.cost}</ExplanationText>
      {explanation.diagram && explanation.formula && (
        <EquationButton equation={{ ...explanation.formula, cue: '' }} open={explain} />
      )}
    </View>
  );
}

function ExplanationPane({
  explain,
  answer,
  besideRail,
  screen,
  position,
  remember,
}: {
  answer: ReaderAnswer;
  explain: () => void;
  besideRail: boolean;
  screen: WorkspaceState['screen'];
  position: number;
  remember: (offset: number) => void;
}) {
  const { question = '', explanation } = answer;
  const summary = cues(question);
  const { height, fontScale } = screen;
  const lineHeight = 18 + useContext(ExplanationOffset);
  const lines = Math.max(1, Math.min(3, Math.floor((height / 5 - 12) / (lineHeight * fontScale))));
  const inset = besideRail ? 0 : screen.left;
  const clearance = besideRail ? screen.right : 8;
  return (
    <ScrollView
      showsVerticalScrollIndicator
      indicatorStyle="white"
      contentInsetAdjustmentBehavior="never"
      automaticallyAdjustsScrollIndicatorInsets={false}
      testID="ReaderExplanation"
      contentOffset={{ x: 0, y: position }}
      scrollEventThrottle={100}
      onScroll={(e) => remember(e.nativeEvent.contentOffset.y)}
      contentContainerStyle={[styles.content, { paddingLeft: 7 + inset, paddingRight: clearance, paddingBottom: screen.bottom + 50 }]}
    >
      <View style={styles.walkthrough}>
        <View testID="ReaderQuestion">
          {summary.length ? (
            summary.slice(0, lines).map((text, i) => (
              <ExplanationText key={i} style={styles.question}>
                • {text}
              </ExplanationText>
            ))
          ) : (
            <ExplanationText style={styles.question} numberOfLines={lines}>
              {question.split(/\n\s*\n/, 1)[0]}
            </ExplanationText>
          )}
        </View>
        {explanation && (
          <>
            <AnswerCue open={explain} lesson={explanation} inset={inset + clearance - 12} />
            {!explanation.guide && <ExplanationText style={styles.takeaway}>{explanation.takeaway}</ExplanationText>}
            {explanation.guide && <DesignAnswer text={explanation.answer} compact />}
            {!explanation.guide && (
              <View style={explanation.diagram ? styles.illustrated : styles.walkthrough}>
                {explanation.choices && <DesignAnswer text={explanation.answer} />}
                {explanation.walkthrough.map((step, index) => (
                  <ExplanationText key={index} style={styles.detail}>
                    {step}
                  </ExplanationText>
                ))}
              </View>
            )}
          </>
        )}
      </View>
      {explanation && <Walkthrough explanation={explanation} explain={explain} />}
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
  if (!answer) return null;
  const { options, anchor } = reading;
  const free = !w.sheet && !w.quick;
  const width = screen.width * (100 - w.share) / 100;
  return (
    <View
      testID={`ReaderRevision-${answer.revision}`}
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
      <View
        style={[styles.pane, { width }, !expanded && styles.hiddenPane]}
        pointerEvents={expanded ? 'auto' : 'none'}
        {...reachable(expanded && !w.panel)}
      >
        <Animated.View style={[styles.paneBody, motion.pane]}>
          <OpenDiagram.Provider value={{ open: () => w.setPanel('explanation'), width }}>
            <ExplanationPane
              explain={() => w.setPanel('formula')}
              key={active}
              answer={answer}
              screen={screen}
              besideRail={options.side === 'Right'}
              position={anchor?.explanation ?? 0}
              remember={(explanation) => reading.remember({ explanation })}
            />
          </OpenDiagram.Provider>
        </Animated.View>
      </View>
      {expanded && free && !w.panel && (
        <PaneDivider
          width={screen.width}
          share={w.share}
          side={options.side}
          resize={w.resize}
          save={w.saveShare}
        />
      )}
    </View>
  );
}

function Status({ w }: { w: WorkspaceState }) {
  const { session, answer } = w;
  if (!answer || session.delivery || session.message) return <Sending session={session} />;
  const failed = !!session.failed.length;
  if (!session.showUpdate && !failed && !session.jobs.length) return null;
  const working = answer.code ? 'Working…' : 'Reading…';
  const label = failed ? 'Could not finish · Retry' : working;
  return (
    <StatusButton
      id="ReaderStatus"
      label={session.showUpdate ? 'View update' : label}
      press={session.showUpdate ?? (() => (failed ? w.setPanel('retry') : w.openCapture()))}
    />
  );
}

const formats = {
  Settings: { icon: 'settings', panel: 'defaults' },
  Code: { icon: 'code', panel: 'code' },
  Columns: { icon: 'book-open', panel: 'columns' },
} as const;

function formatControls({ reading, setPanel, expanded, answer }: WorkspaceState): RailGroup {
  const items: RailGroup = reading.state.order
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
  if (expanded && answer) return items.filter((item) => item.menu === 'code');
  const settings = items.findIndex((item) => item.id === 'ReaderOptionsSettings');
  items.splice(Math.max(0, settings), 0, {
    id: 'ReaderOpenPair',
    label: 'Connect to RCA',
    icon: 'plug',
    press: () => setPanel('pair'),
  });
  return items;
}

function reviewControls(w: WorkspaceState): RailGroup {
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
      press: () =>
        Platform.OS === 'ios' ? w.showQuick({ menu: 'comments' }) : setPanel('comments'),
    },
    {
      id: 'ReaderHistory',
      label: 'History',
      badge: w.place.unread,
      icon: cursor && hasFork(book, cursor) ? 'network' : 'clock',
      press: () => setPanel('history'),
    },
    ...(w.focusable ? focus : []),
  ];
}

function explanationControls(w: WorkspaceState): RailGroup {
  return [
    {
      id: 'ReaderExpandExplanation',
      label: 'Expand explanation',
      icon: 'maximize-2',
      disabled: !w.answer?.explanation,
      press: () => {
        w.session.holdRevision();
        w.setPanel('explanation');
      },
    },
    {
      id: 'ReaderToggle',
      label: 'Minimize explanation',
      icon: 'chevron-down',
      press: w.toggle,
    },
  ];
}

function explanationLabel({ replies, unread }: WorkspaceState['place']) {
  if (!replies.length) return 'Open explanation';
  return unread === 1 ? 'Open new answer' : 'Review new answers';
}

function openControls(w: WorkspaceState): RailGroup {
  if (!w.answer) {
    return [{ id: 'ReaderStart', label: 'New problem', icon: 'plus', press: () => w.openCapture('new') }];
  }
  const items: RailGroup = [
    {
      id: 'ReaderAdd',
      label: 'Add',
      icon: 'plus',
      menu: 'add',
      press: () => w.setPanel('add'),
    },
  ];
  if (w.answer.code?.length || w.answer.explanation) {
    items.push({ id: 'ReaderToggle', label: explanationLabel(w.place), badge: w.place.unread, press: w.toggle });
  }
  return items;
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
  const format = formatControls(w);
  const lower = expanded ? explanationControls(w) : openControls(w);
  const pairing = format.findIndex((item) => item.id === 'ReaderOpenPair');
  return (
    <Animated.View
      onTouchStart={motion.hold}
      onTouchEnd={motion.brighten}
      onTouchCancel={motion.brighten}
      {...reachable(!panel)}
      pointerEvents={panel ? 'none' : 'box-none'}
      style={[styles.actions, { bottom, right, opacity: quick || !w.answer ? 1 : motion.opacity }, panel && styles.hidden]}
    >
      {!w.answer && !quick && (
        <PlacedText
          pointerEvents="none"
          style={[styles.hint, { bottom: w.session.paired ? 2 : 58 + (format.length - pairing - 1) * 44 }]}
        >
          {w.session.paired ? 'Tap + to start a new problem →' : 'Connect to RCA →'}
        </PlacedText>
      )}
      {expanded && !quick && (
        <>
          <Navigation w={w} />
          <Glass>
            <View style={styles.navigation}>
              {reviewControls(w).map((item) => <Action key={item.id} {...item} />)}
            </View>
          </Glass>
        </>
      )}
      <Rail
        quick={quick}
        show={w.showQuick}
        options={reading.options}
        counts={w.answer ? w.page.plan.available : settings.columns.slice(1)}
        change={reading.change}
        capture={w.openCapture}
        groups={[format, lower]}
      />
    </Animated.View>
  );
}

/** How far a settings menu sits above the rail's button that opened it. */
function settingsOffset(mode: SettingsPanel, w: WorkspaceState) {
  if (mode === 'comments') return 52;
  const lower = w.expanded ? explanationControls(w) : openControls(w);
  const format = formatControls(w);
  const index = format.findIndex((item) => item.menu === mode);
  return 36 + (lower.length + format.length - 1 - index) * 44;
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
      share={w.share}
      saveShare={w.saveShare}
      right={screen.right}
      bottom={screen.bottom + settingsOffset(mode, w)}
      close={w.close}
      options={defaults ? preset : reading.options}
      counts={w.answer ? w.page.plan.available : settings.columns.slice(1)}
      change={(next) => (defaults ? reading.preset(next, known()) : reading.change(next))}
      order={order}
      reorder={(next) => reading.update({ order: next })}
    />
  );
}

const additions = [
  {
    mode: 'new',
    mark: '+',
    title: 'New problem',
    hint: 'Start without the previous code or screenshots',
  },
  {
    mode: 'fork',
    mark: '?',
    title: 'New question',
    hint: 'Branch from the selected answer',
  },
  {
    mode: 'continue',
    mark: '↳',
    title: 'Follow-up',
    hint: 'Continue from this answer',
  },
] as const;

function AddMenu({ w }: { w: WorkspaceState }) {
  return (
    <GlassMenu height={154} bottom={w.screen.bottom + 52} right={w.screen.right} close={w.close}>
      <View style={styles.add}>
        {additions.map(({ mode, mark, title, hint }, i) => (
          <Pressable
            key={mode}
            testID={'ReaderMode-' + mode}
            accessibilityRole="button"
            accessibilityHint={hint}
            onPress={() => w.openCapture(mode)}
            style={({ pressed }) => [styles.choice, pressed && styles.pressed]}
          >
            <PlacedText style={styles.mark}>{mark}</PlacedText>
            <PlacedText style={[styles.choiceTitle, !!i && styles.separator]}>{title}</PlacedText>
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
    case 'explanation':
      return w.answer?.explanation ? <ExplanationDetail lesson={w.answer.explanation} close={close} /> : null;
    case 'formula':
      return w.answer?.explanation ? <FormulaDetail lesson={w.answer.explanation} close={close} /> : null;
    case 'history':
      return (
        <History
          book={session.book}
          right={screen.right}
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
    case 'pair':
    case 'capture':
      return (
        <Capture
          session={session}
          pseudo={w.reading.options.language === 'Pseudocode'}
          mode={panel === 'pair' ? 'new' : w.mode}
          startPairing={panel === 'pair'}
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
  chat,
}: {
  session: Session;
  chat?: (thread?: string) => void;
}) {
  const w = useWorkspace(session);
  const { panel, quick, screen } = w;
  return (
    <ExplanationOffset.Provider value={Number(w.reading.options.explanationSize)}>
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
        {w.sheet && panel !== 'defaults' && panel !== 'formula' && panel !== 'explanation' && (
          <View style={[styles.actions, { right: screen.right, bottom: screen.bottom }]}>
            <Glass>
              <Action id="ReaderCloseHistory" icon="x" label="Close" press={w.close} />
            </Glass>
          </View>
        )}
      </View>
    </ExplanationOffset.Provider>
  );
}

const styles = StyleSheet.create({
  workspace: { flex: 1, flexDirection: 'row' },
  screen: { flex: 1, flexDirection: 'row', backgroundColor: '#11151f' },
  pane: {
    flexGrow: 0,
    flexShrink: 0,
  },
  paneBody: {
    flex: 1,
    backgroundColor: '#191f2b',
  },
  content: {
    paddingLeft: 7,
    paddingRight: 12,
    paddingTop: 12,
    paddingBottom: 12,
    gap: 8,
  },
  question: {
    color: '#84e6d1',
    fontWeight: '600',
    fontSize: 14,
    lineHeight: 18,
  },
  takeaway: { color: '#eef3fa', fontSize: 15, fontWeight: '600' },
  walkthrough: { gap: 8 },
  illustrated: { gap: 4 },
  detailsHeading: { color: '#84e6d1', fontSize: 14, marginTop: 6 },
  detail: { color: '#d9e3f2', fontSize: 14, lineHeight: 19 },
  actions: {
    position: 'absolute',
    flexDirection: 'row',
    alignItems: 'flex-end',
    gap: 8,
  },
  hint: { lineHeight: 44, color: '#b4c3d7', fontSize: 16, fontWeight: '500' },
  hidden: { display: 'none' },
  hiddenPane: Platform.OS === 'web' ? { display: 'none' } : { position: 'absolute', right: 0, height: '100%', opacity: 0 },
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
