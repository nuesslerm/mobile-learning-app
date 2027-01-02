import { PlacedText, useReducedMotion } from '@lib/skin/ui';
import { useRef, useState } from 'react';
import {
  Animated,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  View,
  type GestureResponderEvent,
} from 'react-native';
import { mapViewport, readingRow, type Options, type Row, type layout } from '../domain/reading';

type Anchor = { step: string; line: number };
type Props = {
  plan: ReturnType<typeof layout>;
  options: Options;
  left: number;
  split: boolean;
  font: number;
  width: number;
  height: number;
  bottom: number;
  opacity: Animated.Value;
  brighten: () => void;
  hold: () => void;
  show: (fold: Row['fold']) => void;
  remember: (p: Anchor) => void;
  anchor?: Anchor;
};
const colors = {
  Dark: ['#151d2b', '#e3eaf6', '#84e6d1', '#d3a7f8', '#243f49', '#86c9ff', '#ffd595'],
  OLED: ['#000', '#fff', '#94f3dc', '#ddaaff', '#193e48', '#96caff', '#ffd595'],
  Light: ['#f7fafc', '#152331', '#006455', '#702ca1', '#d4efeb', '#1257a2', '#994000'],
};
const parts =
  /(\b(?:def|for|in|while|not|return|if|yield|else|elif|and|or|class|break|continue|from|import|[A-Z_]{2,})\b|\b\d+\b|\b\w+(?=\()|[()[\]{}])/g;
function Line({
  row,
  options: o,
  font,
  height,
  show,
}: {
  row: Row;
  options: Options;
  font: number;
  height: number;
  show: Props['show'];
}) {
  const palette = colors[o.theme as keyof typeof colors] ?? colors.Dark;
  const indent = row.text.length - row.text.trimStart().length;
  // Single-line web text collapses leading spaces, including spaces before syntax spans.
  const text = Platform.OS === 'web' ? '\u00a0'.repeat(indent) + row.text.slice(indent) : row.text;
  const comment = row.comment;
  const style = {
    fontFamily: Platform.OS === 'ios' ? 'Menlo' : 'monospace',
    fontSize: font,
    lineHeight: height,
    color: palette[comment ? 2 : 1],
  };
  const number = o.numbers === 'On' ? String(row.line).padStart(3, '\u00a0') + '\u00a0' : '';
  if (row.fold)
    return (
      <Pressable
        onPress={() => show(row.fold)}
        accessibilityLabel={row.fold === 'imports' ? 'Show imports' : 'Show full code'}
        accessibilityRole="button"
        style={{ height, justifyContent: 'center' }}
        hitSlop={{ top: 12, bottom: 12 }}
      >
        <PlacedText allowFontScaling={false} style={[style, { color: palette[2] }]}>
          {text}
        </PlacedText>
      </Pressable>
    );
  return (
    <View
      style={{
        height,
        paddingLeft: 4,
        backgroundColor: row.emphasis ? palette[4] : indent && o.scope === 'On' ? '#809abb0a' : palette[0],
        borderLeftWidth: 2,
        borderLeftColor: row.emphasis ? palette[2] : 'transparent',
      }}
    >
      {o.guides === 'On' &&
        Array.from({ length: Math.min(16, Math.floor(indent / Number(o.indent))) }, (_, i) => (
          <View
            key={i}
            style={{
              position: 'absolute',
              height,
              width: 1,
              backgroundColor: '#8298b632',
              left: 4 + font * 0.602 * (number.length + i * Number(o.indent)),
            }}
          />
        ))}
      <PlacedText
        numberOfLines={1}
        allowFontScaling={false}
        style={[style, text.trimStart().startsWith('END ') && styles.muted]}
      >
        {number}
        {comment
          ? text
          : text.split(parts).map((token, i) => {
              if (i % 2 === 0) return token;
              const bracket = /^[()[\]{}]$/.test(token);
              const shade = bracket
                ? o.brackets === 'On'
                  ? 6
                  : 1
                : o.colors === 'Off'
                  ? 1
                  : /^\d/.test(token)
                    ? 6
                    : /^[a-z_]/.test(token) &&
                        /^\w+$/.test(token) &&
                        ![
                          'def',
                          'for',
                          'in',
                          'while',
                          'not',
                          'return',
                          'if',
                          'yield',
                          'else',
                          'elif',
                          'and',
                          'or',
                          'class',
                          'break',
                          'continue',
                          'from',
                          'import',
                        ].includes(token)
                      ? 5
                      : 3;
              return (
                <PlacedText allowFontScaling={false} key={i} style={[style, { color: palette[shade] }]}>
                  {token}
                </PlacedText>
              );
            })}
      </PlacedText>
    </View>
  );
}
function Sheet({ rows, settings: s }: { rows: Row[]; settings: Props }) {
  const groups: { id: string; rows: Row[] }[] = [];
  for (const r of rows) {
    if (groups.at(-1)?.id !== r.step) groups.push({ id: r.step, rows: [] });
    groups[groups.length - 1].rows.push(r);
  }
  return (
    <View style={{ paddingLeft: s.left, paddingTop: 6 }}>
      {groups.map((g) => (
        <View key={g.id} testID={g.rows.some((r) => !r.fold) ? 'ReaderCode-' + g.id : undefined}>
          {g.rows.map((r, i) => (
            <Line
              key={i}
              row={r}
              options={s.options}
              font={s.font}
              height={s.plan.lineHeight}
              show={s.show}
            />
          ))}
        </View>
      ))}
    </View>
  );
}
/** One column scrolls down line by line, several scroll sideways page by page. */
function spreadLayout({ plan, split, left, width, height, bottom }: Props) {
  const { pages, lineHeight, wrapped } = plan;
  const count = split ? 1 : plan.n;
  if (count === 1)
    return {
      vertical: true,
      inset: 0,
      wide: width,
      total: wrapped.length,
      shown: (height - 12) / lineHeight,
      clearance: bottom + 48,
      stride: lineHeight,
    };
  const inset = count === 3 || pages.length > count ? left : 0;
  const wide = (width - inset) / count;
  return { vertical: false, inset, wide, total: pages.length, shown: count, clearance: 0, stride: wide };
}

function mapPlacement({ options, split, width, bottom, left }: Props) {
  const horizontal = options.map === 'Bottom';
  const length = Math.min(split ? 132 : 152, width * 0.46);
  const mapEdge = split ? (options.side === 'Right' ? { right: 8 } : { left: 8 }) : { right: 62 };
  const edge = horizontal
    ? { bottom, ...mapEdge, width: length, height: 44 }
    : { bottom, ...(options.map === 'Left' ? { left } : mapEdge), width: 44, height: length };
  return { horizontal, length, edge };
}

function mapBars({ pages, wrapped, capacity }: Props['plan'], vertical: boolean, horizontal: boolean) {
  if (!vertical) return pages;
  if (!horizontal) return [wrapped];
  return Array.from({ length: Math.ceil(wrapped.length / capacity) }, (_, i) =>
    wrapped.slice(i * capacity, (i + 1) * capacity)
  );
}

function Minimap({
  settings: s,
  vertical,
  wide,
  lens,
  position,
  label,
  scrollTo,
  move,
}: {
  settings: Props;
  vertical: boolean;
  wide: number;
  lens: ReturnType<typeof mapViewport>;
  position: number;
  label: string | undefined;
  scrollTo: (offset: number) => void;
  move: (unit: number) => void;
}) {
  const { range, at, viewport, percent } = lens;
  const { horizontal, length, edge } = mapPlacement(s);
  const [tracking, track] = useState(false);
  const reduced = useReducedMotion();
  const target = useRef(0);
  function seek(e: GestureResponderEvent) {
    const ratio = (horizontal ? e.nativeEvent.locationX : e.nativeEvent.locationY) / length;
    target.current = lens.seek(ratio);
    scrollTo(target.current);
  }
  function release() {
    track(false);
    s.brighten();
    if (!vertical) move(Math.round(target.current / wide));
  }
  return (
    <Animated.View
      testID="ReaderMap"
      accessible
      accessibilityRole="adjustable"
      accessibilityLabel="Code minimap"
      accessibilityValue={{
        min: 0,
        max: Math.ceil(range),
        now: Math.max(0, Math.min(Math.round(position), Math.ceil(range))),
        text: label,
      }}
      accessibilityActions={[{ name: 'increment' }, { name: 'decrement' }]}
      onAccessibilityAction={(e) => {
        s.brighten();
        move(Math.round(at) + (e.nativeEvent.actionName === 'increment' ? 1 : -1));
      }}
      onStartShouldSetResponder={() => true}
      onResponderGrant={(e) => {
        track(true);
        s.hold();
        seek(e);
      }}
      onResponderMove={seek}
      onResponderRelease={release}
      onResponderTerminate={release}
      style={[
        styles.map,
        edge,
        {
          opacity: tracking ? 1 : s.opacity,
          transform: [{ scale: tracking && !reduced ? 1.06 : 1 }],
        },
      ]}
    >
      <View pointerEvents="none" style={[styles.fill, { flexDirection: horizontal ? 'row' : 'column' }]}>
        {mapBars(s.plan, vertical, horizontal).map((bar, i) => (
          <View
            key={i}
            style={{
              flex: vertical && horizontal ? bar.length : 1,
              padding: 3,
              overflow: 'hidden',
            }}
          >
            {bar
              .filter((_, j) => j % Math.ceil(bar.length / 100) === 0)
              .map((r, j) => (
                <View
                  key={j}
                  style={{
                    flex: 1,
                    maxHeight: 1,
                    marginBottom: 0.55,
                    width: (Math.min(98, Math.max(5, r.text.length * 2)) + '%') as `${number}%`,
                    backgroundColor: r.emphasis ? '#9cfbea' : '#879bb4',
                  }}
                />
              ))}
          </View>
        ))}
        <View
          style={[
            styles.lens,
            horizontal
              ? { left: `${percent}%`, width: `${viewport}%`, top: 0, bottom: 0 }
              : { top: `${percent}%`, height: `${viewport}%`, left: 0, right: 0 },
          ]}
        />
      </View>
    </Animated.View>
  );
}

function mapFooter({ split, options }: Props, vertical: boolean, range: number, clearance: number) {
  return !split && vertical && range && options.map === 'Bottom' ? clearance : 0;
}

export function Spread(s: Props) {
  const { options: o, plan, width, height, anchor } = s;
  const { pages, lineHeight, wrapped } = plan;
  const { vertical, inset, wide, total, shown, clearance, stride } = spreadLayout(s);
  const scroll = useRef<React.ComponentRef<typeof ScrollView>>(null);
  const [position, setPosition] = useState(0);
  const lens = mapViewport(total, shown, stride, clearance, position);
  const { range, at } = lens;
  const footer = mapFooter(s, vertical, range, clearance);
  function scrollTo(offset: number) {
    scroll.current?.scrollTo({
      x: vertical ? 0 : offset,
      y: vertical ? offset : 0,
      animated: false,
    });
    setPosition(offset);
  }
  function move(unit: number) {
    scrollTo(lens.scrollTo(unit));
  }
  const restored = useRef(false);
  function restore() {
    if (restored.current || !wrapped.length) return;
    restored.current = true;
    if (!anchor) return;
    const row = readingRow(wrapped, anchor);
    if (!row) return;
    move(vertical ? wrapped.indexOf(row) : pages.findIndex((p) => p.includes(row)));
  }
  const palette = colors[o.theme as keyof typeof colors] ?? colors.Dark;
  const label = (vertical ? wrapped[Math.floor(at)] : pages[Math.round(at)]?.[0])?.step;
  return (
    <View style={{ width, height, backgroundColor: palette[0] }}>
      <ScrollView
        ref={scroll}
        testID="ReaderCode"
        showsVerticalScrollIndicator={false}
        showsHorizontalScrollIndicator={false}
        horizontal={!vertical}
        bounces={false}
        scrollEnabled={range > 0}
        snapToInterval={vertical ? undefined : wide}
        decelerationRate="fast"
        disableIntervalMomentum={!vertical}
        onContentSizeChange={restore}
        scrollEventThrottle={32}
        onScroll={(e) => {
          const offset = vertical ? e.nativeEvent.contentOffset.y : e.nativeEvent.contentOffset.x;
          setPosition(offset);
          const row = vertical
            ? wrapped[Math.min(wrapped.length - 1, Math.max(0, Math.ceil(offset / lineHeight)))]
            : pages[Math.round(offset / wide)]?.[0];
          if (row) s.remember({ line: row.line, step: row.step });
        }}
        style={{ marginLeft: inset, marginBottom: footer }}
        contentContainerStyle={vertical ? { paddingBottom: 6 + (range ? clearance - footer : 0) } : undefined}
      >
        {vertical ? (
          <Sheet rows={wrapped} settings={s} />
        ) : (
          pages.map((page, i) => (
            <View key={i} style={{ width: wide }}>
              <Sheet rows={page} settings={i === 0 && !inset ? s : { ...s, left: 6 }} />
            </View>
          ))
        )}
      </ScrollView>
      {vertical && position > lineHeight && o.sticky === 'On' && label && (
        <View pointerEvents="none" style={[styles.caption, { left: s.left }]}>
          <PlacedText style={styles.captionText}>{label}</PlacedText>
        </View>
      )}
      {o.map !== 'Off' && total > 0 && (o.map !== 'Bottom' || range > 0) && (
        <Minimap
          settings={s}
          vertical={vertical}
          wide={wide}
          lens={lens}
          position={position}
          label={label}
          scrollTo={scrollTo}
          move={move}
        />
      )}
    </View>
  );
}
const styles = StyleSheet.create({
  muted: { opacity: 0.75 },
  map: {
    position: 'absolute',
    overflow: 'hidden',
    borderRadius: 9,
    backgroundColor: '#192532df',
  },
  fill: { flex: 1 },
  lens: {
    position: 'absolute',
    borderRadius: 8,
    borderWidth: 1,
    borderColor: '#9dc7e7',
    backgroundColor: '#71a9da22',
  },
  caption: {
    position: 'absolute',
    top: 0,
    backgroundColor: '#213345ed',
    paddingHorizontal: 6,
    borderRadius: 6,
  },
  captionText: { color: '#95ead5', fontSize: 10 },
});
