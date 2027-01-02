import { useState } from 'react';

import { equalShare } from '../domain/paneSplit';
import { progress } from '../domain/journal';
import { layout, rowsFor, type Options } from '../domain/reading';
import type { useJournal } from '../state/useJournal';
import { useReading } from '../state/useReading';
import type { QuickMenu } from './Action';
import { useControlMotion } from './useControlMotion';
import { useScreen } from './useScreen';

export type Session = ReturnType<typeof useJournal>;
export type Answer = NonNullable<Session['answer']>;
type Mode = 'new' | 'fork' | 'continue';
export type SettingsPanel = 'code' | 'columns' | 'defaults' | 'comments';
type Panel = SettingsPanel | 'explanation' | 'formula' | 'sources' | 'pair' | 'capture' | 'retry' | 'add' | 'history';

/** Focus hides code around the answer's own steps, so every shown section needs its pseudocode. */
function canFocus(answer: Answer, options: Options) {
  if (!answer.focusSteps?.length) return false;
  return options.language !== 'Pseudocode' || !answer.code?.some((part) => !part.pseudo?.length);
}

function codePage(
  answer: Answer | undefined,
  options: Options,
  focus: readonly string[] | undefined,
  expanded: boolean,
  screen: ReturnType<typeof useScreen>,
  share: number
) {
  const left = expanded && options.side === 'Left' ? 4 : screen.left;
  const font = Number(options.size) * screen.fontScale;
  const width = expanded ? screen.width * share / 100 : screen.width;
  const columns = expanded ? '1' : options.columns;
  const rows = rowsFor(answer?.code ?? [], options, focus);
  const plan = layout(rows, { ...options, columns }, width, screen.height, font, left);
  return { plan, left, font, width };
}

function fontKey(path: Session['path']) {
  const first = path?.prefix[0]?.turn ?? path?.local[0];
  return first ? first + '-base' : undefined;
}

export function useWorkspace(session: Session) {
  const { book, path, cursor, answer } = session;
  const motion = useControlMotion();
  const screen = useScreen();
  const [manualPanel, setPanel] = useState<Panel>();
  const [dismissed, dismiss] = useState<string>();
  const [quick, setQuick] = useState<QuickMenu>();
  const [mode, setMode] = useState<Mode>('continue');
  const failure = session.failed[0]?.attempt;
  const panel = manualPanel ?? (failure && failure !== dismissed && !quick ? 'retry' : undefined);
  const [expanded, setExpanded] = useState(!!answer);
  const place = progress(book, path, cursor);
  const { steps, replies, unread } = place;
  const active = answer ? answer.id + '-' + (cursor?.option ?? 'base') : undefined;
  const reading = useReading(active, fontKey(path));
  const { options } = reading;
  const [preview, resize] = useState<number>();
  const share = preview ?? reading.state.codeShare ?? equalShare;
  const focused = reading.state.focus;
  const focusable = !!answer && canFocus(answer, options);
  const page = codePage(
    answer,
    options,
    focused && focusable ? answer?.focusSteps : undefined,
    expanded,
    screen,
    share
  );
  const sheet =
    panel === 'explanation' ||
    panel === 'formula' ||
    panel === 'history' ||
    panel === 'sources' ||
    panel === 'defaults';

  function openUnread() {
    if (replies.length === 1 && unread === 1) session.select(replies[0].id, { turn: replies[0].local[0] });
    else if (replies.length) setPanel('history');
  }
  return {
    session,
    answer,
    motion,
    screen,
    page,
    share,
    resize,
    saveShare(codeShare: number) {
      resize(undefined);
      reading.update({ codeShare });
    },
    place,
    reading,
    active,
    panel,
    setPanel,
    quick,
    mode,
    expanded,
    focused,
    focusable,
    sheet,
    setFocused(focus: boolean) {
      session.holdRevision();
      reading.update({ focus });
    },
    showQuick(next?: QuickMenu) {
      setQuick(next);
      motion.brighten();
    },
    go(to: number) {
      if (!path || !steps[to]) return;
      motion.brighten();
      session.select(path.id, steps[to]);
    },
    close() {
      if (panel === 'retry') dismiss(failure);
      if (panel === 'capture' || panel === 'pair') session.dismissMessage();
      setPanel(undefined);
      motion.brighten();
    },
    expand: () => setExpanded(true),
    openCapture(next: Mode = 'continue') {
      setMode(next);
      motion.brighten();
      setPanel('capture');
    },
    toggle() {
      session.holdRevision();
      motion.brighten();
      if (!expanded) openUnread();
      setExpanded(!expanded);
      motion.slide(expanded ? 1 : -1);
    },
  };
}
export type WorkspaceState = ReturnType<typeof useWorkspace>;
