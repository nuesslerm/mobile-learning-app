import { useOnUnmount } from '@lib/effects';
import { useRef, useState } from 'react';
import { StyleSheet, View } from 'react-native';
import { codeShare, draggedShare, maxShare, minShare } from '../domain/paneSplit';

type Props = {
  width: number;
  share: number;
  side: string;
  resize: (next?: number) => void;
  save: (next: number) => void;
};

type Drag = {
  x: number;
  y: number;
  initial: number;
  ready: boolean;
  timer: ReturnType<typeof setTimeout>;
};

export function PaneDivider({ width, share, side, resize, save }: Props) {
  const drag = useRef<Drag | undefined>(undefined);
  const [active, setActive] = useState(false);
  const left = width * (side === 'Left' ? 100 - share : share) / 100;
  useOnUnmount(() => {
    clearTimeout(drag.current?.timer);
    if (drag.current?.ready) resize(undefined);
  });
  function begin(x: number, y: number) {
    clearTimeout(drag.current?.timer);
    const timer = setTimeout(() => {
      if (!drag.current) return;
      drag.current.ready = true;
      setActive(true);
    }, 320);
    drag.current = { x, y, initial: share, timer, ready: false };
  }
  function finish(x?: number) {
    const start = drag.current;
    if (!start) return;
    clearTimeout(start.timer);
    drag.current = undefined;
    setActive(false);
    if (!start.ready) return;
    if (x === undefined) resize(undefined);
    else save(draggedShare(start.initial, x - start.x, width, side));
  }
  function move(x: number, y: number) {
    const start = drag.current;
    if (!start) return;
    if (start.ready) resize(draggedShare(start.initial, x - start.x, width, side));
    else if (Math.hypot(x - start.x, y - start.y) > 14) finish();
  }
  return (
    <View
      testID="ReaderDivider"
      style={[styles.track, { left: left - 22 }]}
      pointerEvents="box-none"
      accessible
      accessibilityRole="adjustable"
      accessibilityLabel="Code pane width"
      accessibilityHint="Hold and drag left or right to resize"
      aria-valuemin={minShare}
      aria-valuemax={maxShare}
      aria-valuenow={share}
      aria-valuetext={share + '%'}
      accessibilityActions={[{ name: 'increment' }, { name: 'decrement' }]}
      onAccessibilityAction={({ nativeEvent }) =>
        save(codeShare(share + (nativeEvent.actionName === 'increment' ? 5 : -5)))
      }
      onStartShouldSetResponder={() => true}
      onResponderGrant={({ nativeEvent: e }) => begin(e.pageX, e.pageY)}
      onResponderMove={({ nativeEvent: e }) => move(e.pageX, e.pageY)}
      onResponderTerminationRequest={() => !drag.current?.ready}
      onResponderTerminate={() => finish()}
      onResponderRelease={({ nativeEvent: e }) => finish(e.pageX)}
    >
      <View style={styles.edge} pointerEvents="box-only">
        <View style={[styles.line, active && styles.lit]} />
      </View>
      <View style={styles.handle} pointerEvents="box-only">
        <View style={[styles.grip, active && styles.lit]} />
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  track: { position: 'absolute', top: 0, bottom: 0, width: 44, alignItems: 'center', justifyContent: 'center' },
  edge: { position: 'absolute', top: 0, bottom: 0, width: 16, alignItems: 'center' },
  handle: { width: 44, height: 64, alignItems: 'center', justifyContent: 'center' },
  line: { position: 'absolute', width: 1, top: 0, bottom: 0, backgroundColor: '#ffffff22' },
  grip: { height: 40, width: 4, borderRadius: 2, backgroundColor: '#748398' },
  lit: { backgroundColor: '#84e6d1' },
});
