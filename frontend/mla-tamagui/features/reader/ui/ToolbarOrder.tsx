import { Icon, PlacedText } from '@lib/skin/ui';
import { useState } from 'react';
import { Pressable, StyleSheet, View, useWindowDimensions } from 'react-native';

type Drag = { index: number; start: number; offset: number };

export function ToolbarOrder({ order, reorder }: { order: string[]; reorder: (next: string[]) => void }) {
  const [drag, setDrag] = useState<Drag>();
  const { fontScale } = useWindowDimensions();
  const height = Math.max(52, Math.ceil(32 * (fontScale || 1)));
  function move(from: number, to: number) {
    if (from === to || !order[to]) return;
    const next = order.slice();
    next.splice(to, 0, ...next.splice(from, 1));
    reorder(next);
  }
  function offset(index: number, distance: number) {
    return Math.max(-index * height, Math.min(distance, (order.length - 1 - index) * height));
  }
  const target = drag && drag.index + Math.round(drag.offset / height);
  function shift(i: number) {
    if (!drag || target === undefined) return 0;
    if (i === drag.index) return drag.offset;
    if (i <= target && i > drag.index) return -height;
    if (i >= target && i < drag.index) return height;
    return 0;
  }
  return (
    <View testID="ReaderToolbarOrder">
      {order.map((name, i) => (
        <View
          key={name}
          style={[
            styles.row,
            { height, transform: [{ translateY: shift(i) }] },
            drag?.index === i && styles.active,
          ]}
        >
          <Icon
            name={name === 'Settings' ? 'settings' : name === 'Code' ? 'code' : 'book-open'}
            color="#b4c3d7"
            size={19}
          />
          <PlacedText style={styles.label}>{name}</PlacedText>
          {[-1, 1].map((delta) => (
            <Pressable
              key={delta}
              testID={'ReaderMove-' + name + '-' + (delta === 1 ? 'down' : 'up')}
              style={styles.action}
              accessibilityLabel={'Move ' + name + (delta === 1 ? ' down' : ' up')}
              accessibilityRole="button"
              disabled={!order[i + delta]}
              onPress={() => move(i, i + delta)}
            >
              <Icon
                name={delta === 1 ? 'chevron-down' : 'chevron-up'}
                size={18}
                color={order[i + delta] ? '#84e6d1' : '#647084'}
              />
            </Pressable>
          ))}
          <View
            style={styles.action}
            accessible
            accessibilityLabel={name + ' position'}
            accessibilityRole="adjustable"
            accessibilityValue={{ min: 1, max: order.length, now: i + 1 }}
            accessibilityActions={[{ name: 'increment' }, { name: 'decrement' }]}
            onAccessibilityAction={({ nativeEvent }) =>
              move(i, i + (nativeEvent.actionName === 'increment' ? 1 : -1))
            }
            onStartShouldSetResponder={() => true}
            onResponderTerminationRequest={() => false}
            onResponderGrant={(e) => setDrag({ index: i, start: e.nativeEvent.pageY, offset: 0 })}
            onResponderMove={(e) => {
              if (drag) setDrag({ ...drag, offset: offset(i, e.nativeEvent.pageY - drag.start) });
            }}
            onResponderRelease={(e) => {
              if (drag) move(i, i + Math.round(offset(i, e.nativeEvent.pageY - drag.start) / height));
              setDrag(undefined);
            }}
            onResponderTerminate={() => setDrag(undefined)}
          >
            {[0, 1, 2].map((line) => (
              <View key={line} style={styles.grip} pointerEvents="none" />
            ))}
          </View>
        </View>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  row: {
    flexDirection: 'row',
    alignItems: 'center',
    paddingLeft: 15,
    paddingRight: 6,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderColor: '#ffffff20',
  },
  active: { backgroundColor: '#2a4050', zIndex: 1, borderRadius: 14 },
  label: { flex: 1, paddingLeft: 12, color: '#f2f7ff', fontSize: 15, fontWeight: '500' },
  action: { width: 44, height: 44, alignItems: 'center', justifyContent: 'center', gap: 3 },
  grip: { width: 19, height: 2, borderRadius: 1, backgroundColor: '#b4c3d7' },
});
