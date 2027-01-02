import { Icon, PlacedText } from '@lib/skin/ui';
import { useRef, useState, type ReactNode } from 'react';
import { Pressable, ScrollView, StyleSheet, View } from 'react-native';
import type { Journal, Path, Position } from '../domain/journal';
import type { Explanation } from '../domain/answer';
import { MathBlock } from './Examples';
import { Glass } from './GlassMenu';

function Disclosure({ title, open, toggle }: { title: string; open: boolean; toggle: () => void }) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={(open ? 'Collapse ' : 'Expand ') + title}
      accessibilityState={{ expanded: open }}
      onPress={toggle}
      style={styles.disclose}
    >
      <Icon name={open ? 'chevron-down' : 'chevron-right'} color="#b4c7da" size={18} />
    </Pressable>
  );
}

function Branch({ last, depth, children }: { last: boolean; depth: number; children: ReactNode }) {
  return (
    <View style={depth < 4 ? styles.indent : undefined}>
      {depth < 4 && (
        <>
          <View pointerEvents="none" style={[styles.stem, last && styles.end]} />
          <View pointerEvents="none" style={styles.arm} />
        </>
      )}
      {children}
    </View>
  );
}

function RowLabel({
  title,
  formula,
  base,
  selected,
}: {
  title: string;
  formula?: Explanation['formula'];
  base: boolean;
  selected: boolean;
}) {
  return (
    <>
      {(!formula || formula.cue) && (
        <PlacedText
          lineBreakStrategyIOS="standard"
          style={[styles.label, base && styles.question, selected && styles.current]}
        >
          {formula?.cue ?? title}
        </PlacedText>
      )}
      {formula && (
        <View pointerEvents="none">
          <MathBlock equation={formula} compact />
          {!!formula.after && <PlacedText style={styles.label}>{formula.after}</PlacedText>}
        </View>
      )}
    </>
  );
}

export function History({ book, select, right }: { book: Journal; right: number; select: (id: string, at?: Position) => void }) {
  const active = book.paths.find((p) => p.id === book.active)!;
  const root = active.prefix.length ? book.turns[active.prefix[0].turn].path : active.id;
  const list = useRef<React.ComponentRef<typeof ScrollView>>(null);
  const selectedRow = useRef<React.ComponentRef<typeof View>>(null);
  const content = useRef<React.ComponentRef<typeof View>>(null);
  const height = useRef(0);
  const moved = useRef(false);
  function revealSelection() {
    if (moved.current || !height.current || !content.current) return;
    // Measure against the scroll content so a scaled web device and native use the same coordinates.
    selectedRow.current?.measureLayout(content.current, (_x, y, _w, h) => {
      if (moved.current || !h) return;
      const offset = Math.min(y, y + h - height.current + 8);
      if (offset > 0) list.current?.scrollTo({ y: offset, animated: false });
    });
  }
  const [open, setOpen] = useState(
    () =>
      new Set([
        'problem-' + root,
        ...active.prefix.map((p) => p.turn),
        ...[...active.prefix, active.cursor].filter((p) => p.option).map((p) => p.turn + '/' + p.option),
        active.cursor.turn,
      ])
  );
  function toggle(key: string) {
    setOpen((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }

  function question(path: Path, key: string, depth: number): ReactNode {
    const turn = book.turns[key];
    const first = key === path.local[0];
    const initial = first && !path.parent;
    const expanded = open.has(key);
    const forks = book.paths.filter((p) => p.parent?.turn === key);
    const choices = turn.alternatives ?? [];
    const direct = forks.some((p) => !p.parent?.option);
    const prefix = active.cursor.turn === key ? 'ReaderApproach-' : 'ReaderEntry-' + key + '-';
    function row(title: string, option?: string, formula?: Explanation['formula']) {
      const selected = active.cursor.turn === key && active.cursor.option === option;
      const followup = first && !!path.parent && !option;
      const disclosure = option ? key + '/' + option : key;
      const collapsible = option
        ? forks.some((p) => p.parent?.option === option)
        : choices.length > 0 || direct;
      return (
        <View
          ref={selected ? selectedRow : undefined}
          collapsable={!selected}
          onLayout={selected ? revealSelection : undefined}
          style={[styles.row, selected && styles.selected]}
        >
          <Pressable
            testID={prefix + (option ?? 'base')}
            accessibilityRole="button"
            accessibilityState={{ selected }}
            accessibilityLabel={(!turn.seen ? 'Unread. ' : '') + (followup ? 'Follow-up. ' : '') + title}
            onPress={() => select(path.id, { turn: key, option })}
            style={({ pressed }) => [styles.target, pressed && styles.pressed]}
          >
            {!turn.seen && !option && <PlacedText style={styles.unread}>New</PlacedText>}
            <View style={styles.copy}>
              {followup && <PlacedText style={styles.tag}>Follow-up</PlacedText>}
              <RowLabel title={title} formula={formula} base={!option} selected={selected} />
            </View>
            {selected && <Icon name="check" size={18} color="#84e6d1" />}
          </Pressable>
          {collapsible && (
            <Disclosure title={title} open={open.has(disclosure)} toggle={() => toggle(disclosure)} />
          )}
        </View>
      );
    }
    function replies(option?: string) {
      return forks
        .filter((p) => p.parent?.option === option)
        .map((child, i, list) => (
          <Branch key={child.id} last={i === list.length - 1} depth={depth + (option ? 1 : 0)}>
            {child.local.map((id) => question(child, id, depth + (option ? 2 : 1)))}
          </Branch>
        ));
    }
    const label = initial ? turn.title || 'Original solution' : turn.question;
    return (
      <View key={key}>
        {row(
          label || 'Reading the question…',
          undefined,
          initial ? turn.explanation?.formula : turn.questionFormula
        )}
        {expanded &&
          choices.map((choice, i) => (
            <Branch key={choice.id} depth={depth} last={i === choices.length - 1 && !direct}>
              {row(choice.title, choice.id, choice.explanation.formula)}
              {open.has(key + '/' + choice.id) && replies(choice.id)}
            </Branch>
          ))}
        {expanded && replies()}
      </View>
    );
  }

  function problem(path: Path) {
    const first = book.turns[path.local[0]];
    const title = first.problemTitle || first.question?.split('\n')[0] || 'Reading the problem…';
    const id = 'problem-' + path.id;
    const expanded = open.has(id);
    function preview() {
      if (!expanded) setOpen((prev) => new Set([...prev, id, first.id]));
      else toggle(id);
    }
    return (
      <View key={path.id} style={styles.problem}>
        <View style={styles.header}>
          <Pressable
            testID={'ReaderPath-' + path.id}
            accessibilityRole="button"
            accessibilityLabel={(expanded ? 'Resume ' : 'Preview ') + title}
            onPress={() => (expanded ? select(path.id) : preview())}
            style={({ pressed }) => [styles.target, pressed && styles.pressed]}
          >
            <PlacedText style={styles.title} numberOfLines={expanded ? undefined : 2}>
              {title}
            </PlacedText>
          </Pressable>
          <Disclosure title={title} open={expanded} toggle={preview} />
        </View>
        {expanded && path.local.map((key) => question(path, key, 0))}
      </View>
    );
  }
  const roots = book.paths.filter((p) => !p.parent).reverse();
  return (
    <View style={styles.pane}>
      <Glass sheet>
        <ScrollView
          ref={list}
          testID="ReaderHistoryPane"
          contentInsetAdjustmentBehavior="never"
          automaticallyAdjustsScrollIndicatorInsets={false}
          style={styles.scroll}
          onLayout={(event) => {
            height.current = event.nativeEvent.layout.height;
            revealSelection();
          }}
          onContentSizeChange={revealSelection}
          onScrollBeginDrag={() => {
            moved.current = true;
          }}
        >
          <View ref={content} style={[styles.list, { paddingRight: right }]} collapsable={false}>
            <PlacedText accessibilityRole="header" style={styles.heading}>
              History
            </PlacedText>
            {roots.filter((p) => p.id === root).map(problem)}
            {roots.filter((p) => p.id !== root).map(problem)}
          </View>
        </ScrollView>
      </Glass>
    </View>
  );
}

const styles = StyleSheet.create({
  pane: {
    backgroundColor: '#171f2d',
    position: 'absolute',
    top: 0,
    bottom: 0,
    right: 0,
    width: '50%',
  },
  scroll: { flex: 1 },
  list: {
    paddingLeft: 9,
    paddingTop: 10,
    paddingBottom: 74,
    gap: 7,
  },
  heading: {
    marginLeft: 12,
    fontSize: 15,
    lineHeight: 21,
    color: '#dce6f4',
    fontWeight: '600',
  },
  problem: { gap: 2 },
  header: {
    flexDirection: 'row',
    alignItems: 'center',
    backgroundColor: '#243145',
    borderRadius: 12,
  },
  title: {
    flex: 1,
    color: '#f1f5fc',
    fontSize: 17,
    fontWeight: '600',
    lineHeight: 22,
  },
  row: { flexDirection: 'row', alignItems: 'center', borderRadius: 10 },
  disclose: {
    height: 44,
    width: 44,
    justifyContent: 'center',
    alignItems: 'center',
  },
  target: {
    flexDirection: 'row',
    alignItems: 'center',
    minHeight: 44,
    flex: 1,
    paddingHorizontal: 12,
    paddingVertical: 8,
    gap: 8,
  },
  pressed: { opacity: 0.65 },
  copy: { flex: 1, gap: 2 },
  label: { color: '#cfdbed', fontSize: 15, lineHeight: 20 },
  question: { fontWeight: '500', color: '#edf3fe' },
  current: { fontWeight: '600', color: '#f1f5fc' },
  tag: { color: '#9eb6cd', fontSize: 12, fontWeight: '600', lineHeight: 16 },
  indent: { paddingLeft: 23 },
  stem: {
    position: 'absolute',
    top: 0,
    left: 12,
    bottom: 0,
    width: 1,
    backgroundColor: '#536984',
  },
  end: { height: 22, bottom: undefined },
  arm: {
    position: 'absolute',
    top: 22,
    left: 12,
    width: 10,
    height: 1,
    backgroundColor: '#536984',
  },
  selected: {
    backgroundColor: '#203d46',
    borderLeftColor: '#84e6d1',
    borderLeftWidth: 3,
  },
  unread: { color: '#84e6d1', fontSize: 13, fontWeight: '600' },
});
