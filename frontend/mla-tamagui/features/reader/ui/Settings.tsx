import { Action } from './Action';
import { ToolbarOrder } from './ToolbarOrder';
import { GlassMenu } from './GlassMenu';
import { Icon, PlacedText } from '@lib/skin/ui';
import { useRef, useState } from 'react';
import { Pressable, ScrollView, StyleSheet, View } from 'react-native';
import { equalShare } from '../domain/paneSplit';
import { defaults, settings, type Setting, type Options } from '../domain/reading';
export const labels: Record<Setting, string> = {
  language: 'Language',
  size: 'Font size',
  explanationSize: 'Explanation size',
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
const explanationTab = 5;
const tabs = ['Code', 'Layout', 'Indentation & scope', 'Syntax & reading aids', 'Toolbar', 'Explanation'];
const tabOrder = [0, explanationTab, 1, 2, 3, 4];
const code: Setting[] = ['language', 'size', 'indent', 'density', 'length', 'imports'];
const groups: Setting[][] = [
  code,
  ['columns', 'split', 'map', 'side', 'theme'],
  ['guides', 'scope', 'sticky', 'compact'],
  ['brackets', 'colors', 'numbers', 'smart'],
  [],
  ['explanationSize'],
];
export const initialOrder = ['Settings', 'Code', 'Columns'];
type Props = {
  mode: 'defaults' | 'code' | 'columns' | 'comments';
  share: number;
  saveShare: (share: number) => void;
  close: () => void;
  bottom: number;
  right: number;
  options: Options;
  counts: string[];
  change: (o: Options) => void;
  order: string[];
  reorder: (o: string[]) => void;
};
const symbols: Partial<Record<Setting, string>> = {
  language: '</>',
  size: 'Aa',
  explanationSize: 'Aa',
  indent: '⇥',
  density: '#',
  length: '···',
  imports: '…',
  columns: 'Ⅱ',
  split: '↳',
  map: '▤',
};
const names: Partial<Record<Setting, string>> = {
  language: 'Solution language',
  size: 'Code font size',
  explanationSize: 'Explanation font size',
  indent: 'Indentation width',
  density: 'Frequency of comments',
  length: 'Length of each comment',
  columns: 'Number of columns',
  map: 'Minimap visibility',
  split: 'Where to split the code',
};
const densitySummaries: Record<string, string> = {
  Medium: 'Medium · Each major step',
  Sparse: 'Sparse · Main ideas',
  Dense: 'Dense · Each operation',
};
const descriptions: Partial<Record<Setting, Record<string, string>>> = {
  density: {
    Hidden: 'Hide all comments',
    Sparse: 'Sparse · Only the main idea',
    Medium: 'Medium · Explain each major step',
    Dense: 'Dense · Explain individual operations',
  },
  length: {
    Brief: 'Brief · What happens',
    Full: 'Full · Explain what and why',
  },
  split: {
    Functions: 'Keep functions together',
    Loops: 'Keep loops together',
    Flow: 'Continuous flow',
  },
  map: {
    Left: 'Left edge',
    Right: 'Right edge',
    Bottom: 'Bottom · Code in columns',
    Off: 'Hide code overview',
  },
  language: {
    'Python 3': 'Python 3 without type hints',
    Pseudocode: 'Pseudocode',
  },
};
export function valueLabel(key: Setting, value: string) {
  if (key === 'size') return value + ' pt';
  if (key === 'explanationSize') return value === '0' ? 'Default' : (Number(value) > 0 ? '+' : '') + value + ' pt';
  if (key === 'indent') return value + ' spaces';
  if (key === 'columns' && value !== 'Auto') return value + (value === '1' ? ' column' : ' columns');
  return descriptions[key]?.[value] ?? value;
}
export function quickLabel(key: Setting) {
  return names[key] ?? labels[key];
}

function defaultLabel(key: Setting) {
  if (key === 'explanationSize') return 'Font for new problems';
  return key === 'language' ? labels[key] : quickLabel(key);
}

export function quickValue(key: Setting, value: string) {
  if (key === 'density') return densitySummaries[value] ?? value;
  if (key === 'indent') return value + ' spaces per nesting level';
  return valueLabel(key, value);
}

export function controlsFor(mode: 'code' | 'columns' | 'comments'): Setting[] {
  if (mode === 'comments') return ['explanationSize', 'density', 'length', 'imports'];
  if (mode === 'columns') return ['columns', 'split', 'map'];
  return code;
}

export function choicesFor(field: Setting, counts?: string[]) {
  return settings[field].filter(
    (value) => !counts || field !== 'columns' || value === 'Auto' || counts.includes(value)
  );
}

function PaneSettings({ share, saveShare }: Pick<Props, 'share' | 'saveShare'>) {
  const equal = share === equalShare;
  return (
    <View style={styles.split}>
      <View style={styles.ratio}>
        <PlacedText style={styles.label}>Code {share}%</PlacedText>
        <PlacedText style={styles.label}>Explanation {100 - share}%</PlacedText>
      </View>
      <View style={styles.meter}>
        <View style={[styles.portion, { flex: share }]} />
        <View style={{ flex: 100 - share }} />
      </View>
      <PlacedText style={styles.value}>Hold the divider and drag to resize both panes.</PlacedText>
      <Pressable
        testID="ReaderResetSplit"
        accessibilityRole="button"
        disabled={equal}
        style={styles.equal}
        onPress={() => saveShare(equalShare)}
      >
        <PlacedText style={equal ? styles.value : styles.reset}>{equal ? 'Equal widths · 50/50' : 'Reset split to 50/50'}</PlacedText>
      </Pressable>
    </View>
  );
}
export function Settings({ mode, options, counts, change, order, reorder, close, right, bottom, share, saveShare }: Props) {
  const personal = mode === 'defaults';
  const [page, setPage] = useState(mode === 'columns' ? 1 : 0);
  const [confirm, setConfirm] = useState(false);
  const [field, setField] = useState<Setting>();
  const strip = useRef<React.ComponentRef<typeof ScrollView>>(null);
  const offset = useRef(0);
  const stripWidth = useRef(0);
  const bounds = useRef<{ x: number; width: number }[]>([]);
  const controls = personal ? groups[page] : controlsFor(mode);
  function reset() {
    if (page === explanationTab) saveShare(equalShare);
    if (page === 4) reorder(initialOrder);
    else
      change({
        ...options,
        ...Object.fromEntries(controls.map((k) => [k, defaults[k]])),
      });
    setConfirm(false);
  }
  const choices = field ? choicesFor(field, personal ? undefined : counts) : [];
  const menuHeight = Math.min(280, 16 + 44 * (field ? 1 + choices.length : controls.length));
  const list = (
    <ScrollView
      key={field ?? page}
      style={styles.scroller}
      contentContainerStyle={!personal && styles.list}
      showsVerticalScrollIndicator={false}
    >
      {(field ? [field] : controls).map((k, i) => {
        const title = personal ? defaultLabel(k) : quickLabel(k);
        const description = personal
          ? k === 'language'
            ? options[k]
            : valueLabel(k, options[k])
          : quickValue(k, options[k]);
        const inline = personal && !field && description.length <= 13;
        return (
          <Pressable
            key={k}
            testID={'Option-' + k}
            accessibilityRole="button"
            accessibilityState={{ expanded: field === k }}
            accessibilityLabel={(field ? 'Back, ' : '') + title + ', ' + description}
            style={({ pressed }) => [styles.row, personal && styles.roomy, pressed && styles.pressed]}
            onPress={() => setField(field ? undefined : k)}
          >
            {!personal && <PlacedText style={styles.symbol}>{symbols[k]}</PlacedText>}
            <View style={[styles.details, inline && styles.inline, (i > 0 || !!field) && styles.line]}>
              <PlacedText style={[styles.label, personal && styles.large]}>{title}</PlacedText>
              <PlacedText style={styles.value}>{description}</PlacedText>
            </View>
            <View style={styles.chevron}>
              {personal && !field && <Icon name="chevron-up" size={14} color="#bbcadc" />}
              <Icon
                name={field ? 'chevron-left' : personal ? 'chevron-down' : 'chevron-right'}
                size={14}
                color="#bbcadc"
              />
            </View>
          </Pressable>
        );
      })}
      {field &&
        choices.map((value) => (
          <Pressable
            key={value}
            testID={'Value-' + field + '-' + value}
            accessibilityRole="button"
            accessibilityState={{ selected: options[field] === value }}
            style={({ pressed }) => [styles.row, pressed && styles.pressed]}
            onPress={() => {
              change({ ...options, [field]: value });
              setField(undefined);
            }}
          >
            <View style={styles.tick}>
              {options[field] === value && <Icon name="check" size={16} color="#f2f7ff" />}
            </View>
            <PlacedText style={[styles.label, styles.large, styles.pick]}>
              {valueLabel(field, value)}
            </PlacedText>
          </Pressable>
        ))}
      {page === explanationTab && !field && <PaneSettings share={share} saveShare={saveShare} />}
      {page === 4 && <ToolbarOrder order={order} reorder={reorder} />}
    </ScrollView>
  );
  if (!personal)
    return (
      <GlassMenu right={right} bottom={bottom} height={menuHeight} close={close}>
        <View style={styles.fill} testID="ReadingOptions">
          {list}
        </View>
      </GlassMenu>
    );
  return (
    <View style={[styles.sheet, { paddingRight: Math.max(12, right) }]} testID="ReadingOptions">
      <View style={styles.handle} />
      <View style={styles.header}>
        <PlacedText style={styles.accent}>
          {confirm ? 'Reset this tab?' : (page === 0 ? 'Code formatting' : tabs[page]).toUpperCase()}
        </PlacedText>
        {confirm && (
          <Pressable style={styles.action} accessibilityRole="button" onPress={() => setConfirm(false)}>
            <PlacedText style={styles.label}>Cancel</PlacedText>
          </Pressable>
        )}
        <Pressable
          testID="ReaderReset"
          accessibilityRole="button"
          style={styles.action}
          onPress={() => {
            if (confirm) {
              reset();
              setField(undefined);
            } else setConfirm(true);
          }}
        >
          <PlacedText style={styles.reset}>{confirm ? 'Confirm' : 'Reset'}</PlacedText>
        </Pressable>
      </View>
      <View style={styles.card}>{list}</View>
      <View style={styles.tabs}>
        <Pressable
          style={styles.action}
          accessibilityRole="button"
          testID="ReaderTabsLeft"
          accessibilityLabel="Scroll tabs left"
          onPress={() => strip.current?.scrollTo({ x: Math.max(0, offset.current - 160) })}
        >
          <Icon name="chevron-left" size={19} color="#e3eaf6" />
        </Pressable>
        <ScrollView
          ref={strip}
          horizontal
          onLayout={(e) => {
            stripWidth.current = e.nativeEvent.layout.width;
          }}
          showsHorizontalScrollIndicator={false}
          scrollEventThrottle={16}
          onScroll={(e) => {
            offset.current = e.nativeEvent.contentOffset.x;
          }}
        >
          {tabOrder.map((i) => (
            <Pressable
              key={tabs[i]}
              testID={'ReaderTab-' + i}
              style={styles.tab}
              onLayout={(e) => {
                bounds.current[i] = e.nativeEvent.layout;
              }}
              accessibilityState={{ selected: page === i }}
              accessibilityRole="tab"
              onPress={() => {
                setField(undefined);
                setConfirm(false);
                setPage(i);
                const tab = bounds.current[i];
                if (!tab) return;
                const end = tab.x + tab.width - stripWidth.current;
                if (tab.x < offset.current || end > offset.current)
                  strip.current?.scrollTo({ x: Math.max(0, Math.min(tab.x, Math.max(offset.current, end))) });
              }}
            >
              <View style={[styles.pill, page === i && styles.selected]}>
                <PlacedText style={[styles.label, page === i && styles.selectedLabel]}>{tabs[i]}</PlacedText>
              </View>
            </Pressable>
          ))}
        </ScrollView>
        <Pressable
          style={styles.action}
          accessibilityRole="button"
          testID="ReaderTabsRight"
          accessibilityLabel="Scroll tabs right"
          onPress={() => strip.current?.scrollTo({ x: offset.current + 160 })}
        >
          <Icon name="chevron-right" size={19} color="#e3eaf6" />
        </Pressable>
        <View style={styles.dismiss}>
          <Action id="ReaderCloseHistory" icon="x" label="Close" press={close} />
        </View>
      </View>
    </View>
  );
}
const styles = StyleSheet.create({
  sheet: {
    position: 'absolute',
    right: 0,
    width: '50%',
    bottom: 0,
    top: 4,
    borderTopLeftRadius: 24,
    backgroundColor: '#10151efc',
    paddingHorizontal: 12,
    paddingBottom: 10,
    borderColor: '#232935',
    borderWidth: StyleSheet.hairlineWidth,
  },
  handle: {
    alignSelf: 'center',
    height: 4,
    width: 42,
    borderRadius: 2,
    backgroundColor: '#556070',
    marginTop: 4,
  },
  header: { flexDirection: 'row', alignItems: 'center', paddingLeft: 12 },
  accent: { flex: 1, color: '#84e6d1', fontSize: 13, fontWeight: '500' },
  reset: { fontSize: 15, color: '#84e6d1' },
  card: {
    flex: 1,
    overflow: 'hidden',
    borderRadius: 16,
    backgroundColor: '#202836',
    marginBottom: 12,
  },
  split: { marginHorizontal: 14, paddingTop: 16, borderTopWidth: StyleSheet.hairlineWidth, borderTopColor: '#ffffff30', gap: 9 },
  ratio: { flexDirection: 'row', justifyContent: 'space-between' },
  meter: { height: 6, flexDirection: 'row', backgroundColor: '#687a93', overflow: 'hidden', borderRadius: 3 },
  portion: { backgroundColor: '#84e6d1' },
  equal: { minHeight: 44, alignSelf: 'flex-end', justifyContent: 'center' },
  row: { flexDirection: 'row', alignItems: 'center', minHeight: 44 },
  pressed: { backgroundColor: '#ffffff14' },
  roomy: { minHeight: 48, paddingLeft: 14 },
  fill: { flex: 1 },
  scroller: { flex: 1 },
  list: { paddingVertical: 7 },
  label: { fontSize: 14, color: '#f2f7ff', fontWeight: '500', flexShrink: 1 },
  value: { fontSize: 13, color: '#c4cedc', flexShrink: 1 },
  large: { fontSize: 15 },
  details: {
    flex: 1,
    minHeight: 44,
    paddingVertical: 3,
    gap: 1,
    justifyContent: 'center',
  },
  inline: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    gap: 10,
  },
  chevron: {
    width: 38,
    alignItems: 'center',
    justifyContent: 'center',
    gap: -6,
  },
  line: { borderTopWidth: StyleSheet.hairlineWidth, borderColor: '#ffffff20' },
  symbol: { width: 46, textAlign: 'center', fontSize: 15, color: '#f2f7ff' },
  tick: { width: 46, alignItems: 'center' },
  pick: { flex: 1, paddingRight: 14, paddingVertical: 3 },
  action: {
    minHeight: 44,
    minWidth: 44,
    paddingHorizontal: 9,
    alignItems: 'center',
    justifyContent: 'center',
  },
  selected: { backgroundColor: '#84e6d1' },
  selectedLabel: { color: '#11151f' },
  tab: { minHeight: 44, justifyContent: 'center', paddingHorizontal: 3 },
  pill: {
    borderRadius: 22,
    paddingHorizontal: 13,
    paddingVertical: 9,
    backgroundColor: '#283141',
  },
  dismiss: { borderRadius: 22, backgroundColor: '#283141', marginLeft: 4 },
  tabs: {
    flexDirection: 'row',
    alignItems: 'center',
    paddingTop: 5,
    minHeight: 54,
    borderTopWidth: StyleSheet.hairlineWidth,
    borderColor: '#455669',
  },
});
