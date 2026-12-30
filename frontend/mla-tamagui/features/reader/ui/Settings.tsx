import { Icon, PlacedText } from '@lib/skin/ui';
import { useRef, useState } from 'react';
import { Pressable, ScrollView, StyleSheet, View } from 'react-native';
import { defaults, settings, type Setting, type Options } from '../domain/reading';
const labels: Record<Setting, string> = {
  language: 'Language',
  size: 'Font size',
  indent: 'Indentation',
  density: 'Comment density',
  length: 'Comment length',
  imports: 'Imports',
  columns: 'Columns',
  split: 'Break at',
  map: 'Minimap',
  side: 'Explanation',
  theme: 'Theme',
  guides: 'Indent guides',
  scope: 'Scope shading',
  brackets: 'Bracket colors',
  colors: 'Syntax colors',
  numbers: 'Line numbers',
  compact: 'Compact blank lines',
  sticky: 'Scope labels',
  smart: 'Smart wrapping',
};
const tabs = ['Code', 'Layout', 'Indentation & scope', 'Syntax & reading aids', 'Toolbar'];
const groups: Setting[][] = [
  ['language', 'size', 'indent', 'density', 'length', 'imports'],
  ['columns', 'split', 'map', 'side', 'theme'],
  ['guides', 'scope', 'sticky', 'compact'],
  ['brackets', 'colors', 'numbers', 'smart'],
  [],
];
export const initialOrder = ['Settings', 'Code', 'Columns'];
type Props = {
  mode: 'defaults' | 'code' | 'columns';
  options: Options;
  counts: string[];
  change: (o: Options) => void;
  order: string[];
  reorder: (o: string[]) => void;
};
function Label({ title, active }: { title: string; active?: boolean }) {
  return <PlacedText style={[styles.label, active && styles.accent]}>{title}</PlacedText>;
}
export function Settings({ mode, options, counts, change, order, reorder }: Props) {
  const personal = mode === 'defaults';
  const [page, setPage] = useState(mode === 'columns' ? 1 : 0);
  const [confirm, setConfirm] = useState(false);
  const [field, setField] = useState<Setting>();
  const strip = useRef<React.ComponentRef<typeof ScrollView>>(null);
  const offset = useRef(0);
  const controls = groups[page];
  function reset() {
    if (page === 4) reorder(initialOrder);
    else change({ ...options, ...Object.fromEntries(controls.map((k) => [k, defaults[k]])) });
    setConfirm(false);
  }
  function move(index: number, to: number) {
    const result = order.slice();
    result.splice(to, 0, ...result.splice(index, 1));
    reorder(result);
  }
  return (
    <View style={[styles.sheet, !personal && styles.menu]} testID="ReadingOptions">
      {personal && (
        <View style={styles.row}>
          <Label title={confirm ? 'Reset this tab?' : 'Defaults for new solutions'} active />
          {confirm && (
            <Pressable style={styles.action} onPress={() => setConfirm(false)} accessibilityRole="button">
              <Label title="Cancel" />
            </Pressable>
          )}
          <Pressable
            testID="ReaderReset"
            accessibilityRole="button"
            onPress={() => (confirm ? reset() : setConfirm(true))}
            style={styles.action}
          >
            <Label title={confirm ? 'Confirm' : 'Reset'} />
          </Pressable>
        </View>
      )}
      <ScrollView key={page} style={styles.scroller} contentContainerStyle={styles.list}>
        {controls.map((k) => (
          <View key={k}>
            <Pressable
              testID={'Option-' + k}
              accessibilityRole="button"
              accessibilityState={{ expanded: field === k }}
              style={styles.row}
              onPress={() => setField(field === k ? undefined : k)}
            >
              <Label title={labels[k]} />
              <Label active title={options[k]} />
              <Icon name="chevron-down" size={14} color="#84e6d1" />
            </Pressable>
            {field === k && (
              <View style={styles.picker}>
                {settings[k]
                  .filter(
                    (value) => personal || k !== 'columns' || value === 'Auto' || counts.includes(value)
                  )
                  .map((value) => (
                    <Pressable
                      key={value}
                      testID={'Value-' + k + '-' + value}
                      accessibilityRole="button"
                      accessibilityState={{ selected: options[k] === value }}
                      style={[styles.action, options[k] === value && styles.selected]}
                      onPress={() => {
                        change({ ...options, [k]: value });
                        setField(undefined);
                      }}
                    >
                      <Label title={value} />
                    </Pressable>
                  ))}
              </View>
            )}
          </View>
        ))}
        {page === 4 &&
          order.map((name, i) => (
            <View key={name} style={styles.row}>
              <Label title={name} />
              {[-1, 1].map((delta) => (
                <Pressable
                  key={delta}
                  style={styles.action}
                  accessibilityLabel={'Move ' + name + (delta === 1 ? ' down' : ' up')}
                  accessibilityRole="button"
                  disabled={!order[i + delta]}
                  onPress={() => move(i, i + delta)}
                >
                  <Icon
                    name={delta === 1 ? 'chevron-down' : 'chevron-up'}
                    size={19}
                    color={order[i + delta] ? '#84e6d1' : '#647084'}
                  />
                </Pressable>
              ))}
            </View>
          ))}
      </ScrollView>
      {personal && (
        <View style={styles.tabs}>
          <Pressable
            style={styles.action}
            accessibilityRole="button"
            accessibilityLabel="Scroll tabs left"
            onPress={() => strip.current?.scrollTo({ x: Math.max(0, offset.current - 160) })}
          >
            <Icon name="chevron-left" size={19} color="#e3eaf6" />
          </Pressable>
          <ScrollView
            ref={strip}
            horizontal
            showsHorizontalScrollIndicator={false}
            scrollEventThrottle={16}
            onScroll={(e) => {
              offset.current = e.nativeEvent.contentOffset.x;
            }}
          >
            {tabs.map((name, i) => (
              <Pressable
                key={name}
                style={[styles.action, page === i && styles.selected]}
                accessibilityRole="tab"
                accessibilityState={{ selected: page === i }}
                onPress={() => {
                  setField(undefined);
                  setConfirm(false);
                  setPage(i);
                }}
              >
                <Label title={name} />
              </Pressable>
            ))}
          </ScrollView>
          <Pressable
            style={styles.action}
            accessibilityRole="button"
            accessibilityLabel="Scroll tabs right"
            onPress={() => strip.current?.scrollTo({ x: offset.current + 160 })}
          >
            <Icon name="chevron-right" size={19} color="#e3eaf6" />
          </Pressable>
        </View>
      )}
    </View>
  );
}
const styles = StyleSheet.create({
  sheet: {
    position: 'absolute',
    right: 0,
    width: '50%',
    bottom: 0,
    top: 0,
    borderTopLeftRadius: 24,
    backgroundColor: '#192334f7',
    padding: 10,
    paddingBottom: 21,
    borderColor: '#455669',
    borderWidth: 1,
  },
  menu: { right: 9, bottom: 12, width: '42%', top: 12, borderRadius: 24, paddingBottom: 6 },
  row: {
    minHeight: 45,
    paddingHorizontal: 9,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
    justifyContent: 'space-between',
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderColor: '#455669',
  },
  label: { color: '#edf3fe', fontSize: 14, flexShrink: 1 },
  accent: { color: '#84e6d1', fontWeight: '600' },
  scroller: { flex: 1 },
  list: { paddingBottom: 76 },
  action: {
    minHeight: 44,
    minWidth: 44,
    paddingHorizontal: 10,
    alignItems: 'center',
    justifyContent: 'center',
    borderRadius: 22,
  },
  picker: { flexDirection: 'row', flexWrap: 'wrap', backgroundColor: '#111a29', borderRadius: 18 },
  selected: { backgroundColor: '#26645f' },
  tabs: { flexDirection: 'row', alignItems: 'center', paddingRight: 102 },
});
