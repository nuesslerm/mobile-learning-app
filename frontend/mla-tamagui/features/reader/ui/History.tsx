import { Icon, PlacedText } from '@lib/skin/ui';
import { Glass } from './GlassMenu';
import { useState } from 'react';
import { Pressable, ScrollView, StyleSheet, View } from 'react-native';
import type { Journal, Path, Position } from '../domain/journal';

export function History({ book, select }: { book: Journal; select: (id: string, at?: Position) => void }) {
  const active = book.paths.find((p) => p.id === book.active)!;
  const ancestry = new Set([active.id, ...active.prefix.map((p) => book.turns[p.turn].path)]);
  const [open, setOpen] = useState(ancestry);
  function expand(id: string) {
    const next = new Set(open);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    setOpen(next);
  }
  function branch(path: Path, depth: number) {
    const expanded = open.has(path.id);
    const first = book.turns[path.local[0]];
    const title = first.question ?? 'Reading the problem…';
    const children = book.paths.filter((p) => p.parent && book.turns[p.parent.turn].path === path.id);
    return (
      <View key={path.id} style={depth > 0 && depth < 4 ? styles.indent : undefined}>
        <View style={styles.headingRow}>
          <Pressable
            testID={'ReaderPath-' + path.id}
            style={styles.disclose}
            accessibilityLabel={(expanded ? 'Collapse ' : 'Expand ') + title}
            accessibilityRole="button"
            accessibilityState={{ expanded }}
            onPress={() => expand(path.id)}
          >
            <Icon name={expanded ? 'chevron-down' : 'chevron-right'} color="#84e6d1" size={17} />
          </Pressable>
          <Pressable
            style={[styles.row, { flex: 1 }]}
            accessibilityRole="button"
            accessibilityLabel={'Resume ' + title}
            onPress={() =>
              !expanded && (children.length || first.alternatives?.length || path.local.length > 1)
                ? expand(path.id)
                : select(path.id)
            }
          >
            {!first.seen && <View style={styles.dot} />}
            <PlacedText style={styles.heading}>{title}</PlacedText>
          </Pressable>
        </View>
        {expanded &&
          path.local.map((key, i) => {
            const turn = book.turns[key];
            const showChoices =
              active.cursor.turn === key ||
              active.prefix.some((p) => p.turn === key && p.option) ||
              (path.id !== active.id && i === 0) ||
              open.has('turn-' + key);
            const options = [
              { id: undefined, title: i === 0 ? 'Original' : turn.question },
              ...(showChoices ? (turn.alternatives ?? []) : []),
            ];
            return (
              <View key={key}>
                {options.map((option) => {
                  const selected = active.cursor.turn === key && active.cursor.option === option.id;
                  const prefix =
                    active.id === path.id && key === active.cursor.turn
                      ? 'ReaderApproach-'
                      : 'ReaderEntry-' + key + '-';
                  return (
                    <View key={option.id ?? 'base'}>
                      <View style={styles.headingRow}>
                        {!showChoices && !!turn.alternatives?.length && (
                          <Pressable
                            accessibilityRole="button"
                            accessibilityLabel={'Show alternatives for ' + turn.question}
                            style={styles.disclose}
                            onPress={() => expand('turn-' + key)}
                          >
                            <Icon name="chevron-right" size={17} color="#84e6d1" />
                          </Pressable>
                        )}
                        <Pressable
                          testID={prefix + (option.id ?? 'base')}
                          accessibilityRole="button"
                          accessibilityState={{ selected }}
                          onPress={() => select(path.id, { turn: key, option: option.id })}
                          style={[
                            styles.row,
                            { flex: 1 },
                            option.id !== undefined && styles.indent,
                            selected && styles.selected,
                          ]}
                        >
                          {!turn.seen && !option.id && <View style={styles.dot} />}
                          <PlacedText style={styles.title}>{option.title}</PlacedText>
                          {selected && <Icon name="check" size={18} color="#84e6d1" />}
                        </Pressable>
                      </View>
                      {children
                        .filter((p) => p.parent?.turn === key && p.parent?.option === option.id)
                        .map((p) => branch(p, depth + 1))}
                    </View>
                  );
                })}
              </View>
            );
          })}
      </View>
    );
  }
  return (
    <View style={styles.pane}>
      <Glass sheet>
        <ScrollView testID="ReaderHistoryPane" contentContainerStyle={styles.list}>
          {book.paths
            .filter((p) => !p.parent)
            .reverse()
            .map((p) => branch(p, 0))}
        </ScrollView>
      </Glass>
    </View>
  );
}
const styles = StyleSheet.create({
  headingRow: { flexDirection: 'row', alignItems: 'center' },
  disclose: { height: 44, width: 44, justifyContent: 'center', alignItems: 'center' },
  pane: { position: 'absolute', top: 0, bottom: 0, right: 0, width: '50%' },
  list: { padding: 10, paddingBottom: 86 },
  row: { flexDirection: 'row', alignItems: 'center', minHeight: 46, padding: 9, gap: 8, borderRadius: 10 },
  heading: { color: '#84e6d1', fontSize: 14, fontWeight: '600', flexShrink: 1 },
  title: { color: '#edf3fe', flexShrink: 1, fontSize: 15, lineHeight: 20 },
  indent: { marginLeft: 14, borderLeftWidth: 1, borderLeftColor: '#435065', paddingLeft: 5 },
  selected: { backgroundColor: '#213f49' },
  dot: { backgroundColor: '#84e6d1', width: 7, height: 7, borderRadius: 4 },
});
