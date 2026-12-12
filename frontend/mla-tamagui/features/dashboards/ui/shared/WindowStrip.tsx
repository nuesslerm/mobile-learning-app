import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { Row, Stack } from '@lib/skin/layout';
import { Chip, Text } from '@lib/skin/ui';
import { useMemo, useRef, useState } from 'react';
import { PanResponder, Pressable, View, type AccessibilityActionEvent } from 'react-native';

import { countIn, formatStamp, isWhole, moveEdge, rangeOf, tapBucket, windowOf, type BucketRange, type Strip } from '../../domain/timeWindow';

const HEIGHT = 44;
const HANDLE = 20;

type Edge = 'start' | 'end';

interface Props {
  strip: Strip;
  range: BucketRange | null;
  onChange: (range: BucketRange | null) => void;
  noun: string;
  testID: string;
}

function Handle({ edge, strip, range, onChange, width, testID }: { edge: Edge; strip: Strip; range: BucketRange; onChange: (r: BucketRange) => void; width: number; testID: string }) {
  const { colors } = useSkinTheme();
  const size = strip.buckets.length;
  const index = edge === 'start' ? range.start : range.end;
  const latest = useRef({ range, width, size });
  latest.current = { range, width, size };
  const origin = useRef(range);
  const pan = useMemo(
    () =>
      PanResponder.create({
        onStartShouldSetPanResponder: () => true,
        onMoveShouldSetPanResponder: () => true,
        onPanResponderGrant: () => {
          origin.current = latest.current.range;
        },
        onPanResponderMove: (_, g) => {
          const { width: w, size: n } = latest.current;
          if (w <= 0 || n === 0) return;
          onChange(moveEdge(strip, origin.current, edge, Math.round(g.dx / (w / n))));
        },
      }),
    [edge, onChange, strip],
  );
  const step = (delta: number) => onChange(moveEdge(strip, range, edge, delta));
  const bucket = strip.buckets[index];
  const at = edge === 'start' ? bucket?.from : bucket?.to;
  const onKeyDown = (e: { nativeEvent: { key: string }; preventDefault: () => void }) => {
    const delta = ({ ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, Home: -size, End: size } as Record<string, number>)[e.nativeEvent.key];
    if (delta === undefined) return;
    e.preventDefault();
    step(delta);
  };
  const left = ((edge === 'start' ? index : index + 1) / Math.max(1, size)) * 100;
  return (
    <View
      {...pan.panHandlers}
      onKeyDown={onKeyDown}
      focusable
      accessible
      role="slider"
      aria-label={edge === 'start' ? 'Window start' : 'Window end'}
      aria-valuemin={0}
      aria-valuemax={size - 1}
      aria-valuenow={index}
      aria-valuetext={at === undefined ? '' : formatStamp(at)}
      accessibilityActions={[{ name: 'increment' }, { name: 'decrement' }]}
      onAccessibilityAction={(e: AccessibilityActionEvent) => step(e.nativeEvent.actionName === 'increment' ? 1 : -1)}
      testID={`${testID}-${edge === 'start' ? 'Start' : 'End'}`}
      style={{ position: 'absolute', top: -4, bottom: -4, left: `${left}%`, width: HANDLE, marginLeft: -HANDLE / 2, alignItems: 'center', justifyContent: 'center', cursor: 'ew-resize' } as never}
    >
      <View style={{ width: 6, height: '70%', borderRadius: 3, backgroundColor: colors.textPrimary, borderWidth: 1, borderColor: colors.bgBase }} />
    </View>
  );
}

/**
 * The whole history as bars of records per stretch of time, with a window over it. Two taps pick a window without drag
 * precision; each edge is a handle that drags, and takes the arrow keys and a screen reader's adjust gestures.
 */
export function WindowStrip({ strip, range, onChange, noun, testID }: Props) {
  const { colors } = useSkinTheme();
  const [anchor, setAnchor] = useState<number | null>(null);
  const [width, setWidth] = useState(0);
  const r = rangeOf(strip, range);
  const window = windowOf(strip, range);
  const top = Math.max(1, ...strip.buckets.map((b) => b.count));
  const pick = (next: BucketRange | null) => {
    Logger.info('dashboards.window.picked', { testID, start: next?.start ?? -1, end: next?.end ?? -1 });
    onChange(next);
  };
  if (strip.buckets.length === 0) return null;
  return (
    <Stack gap="xs" testID={testID}>
      <Row align="center" gap="sm">
        <Text variant="muted" caps grow>Time window</Text>
        <Text variant="small" testID={`${testID}-Count`}>{`${countIn(strip, range)} ${noun}`}</Text>
        <Chip label="All" size="sm" selected={isWhole(strip, range)} onPress={() => { setAnchor(null); pick(null); }} testID={`${testID}-All`} />
      </Row>
      <View style={{ height: HEIGHT }} onLayout={(e) => setWidth(e.nativeEvent.layout.width)}>
        <View style={{ flexDirection: 'row', alignItems: 'flex-end', height: '100%', borderRadius: 6, backgroundColor: colors.translucentFill }}>
          {strip.buckets.map((bucket, i) => {
            const inside = i >= r.start && i <= r.end;
            return (
              <Pressable
                key={i}
                accessibilityRole="button"
                accessibilityLabel={`${formatStamp(bucket.from)}, ${bucket.count} ${noun}`}
                accessibilityState={{ selected: inside }}
                onPress={() => {
                  const next = tapBucket(anchor, i);
                  setAnchor(next.anchor);
                  pick(next.range);
                }}
                testID={`${testID}-Bucket-${i}`}
                style={{ flex: 1, height: '100%', justifyContent: 'flex-end', paddingHorizontal: 1, backgroundColor: inside ? colors.translucentFill : 'transparent' }}
              >
                <View style={{ height: `${bucket.count === 0 ? 4 : 12 + (bucket.count / top) * 80}%`, borderRadius: 2, backgroundColor: inside ? colors.accentBlue : colors.inkFaint, opacity: anchor === i ? 0.6 : 1 }} />
              </Pressable>
            );
          })}
        </View>
        <Handle edge="start" strip={strip} range={r} onChange={pick} width={width} testID={testID} />
        <Handle edge="end" strip={strip} range={r} onChange={pick} width={width} testID={testID} />
      </View>
      <Row align="center" gap="sm">
        <Text variant="muted" testID={`${testID}-From`}>{formatStamp(window.from)}</Text>
        <Text variant="muted" grow>{anchor === null ? '' : ' · tap a second bar to close the window'}</Text>
        <Text variant="muted" testID={`${testID}-To`}>{`${formatStamp(Math.min(window.to, strip.end))} UTC`}</Text>
      </Row>
    </Stack>
  );
}
