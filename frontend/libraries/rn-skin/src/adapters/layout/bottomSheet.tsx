import { KeyboardAvoidingSurface, type BottomSheetProps } from '@lib/skin';
import { useOnUnmount } from '@lib/effects';
import { useReducedMotion } from '@lib/orca-skin/ui';
import { useMemo, useRef, useState, type ComponentRef, type ReactNode } from 'react';
import { Animated, Easing, Modal, Platform, Pressable, StyleSheet, type View } from 'react-native';

type Dismiss = (after?: () => void) => void;

/** A panel that slides up over a dimmed screen; a tap outside, or the system back, slides it away. */
export function BottomSheet({ visible = true, onDismiss, ...props }: BottomSheetProps) {
  const close = useRef<() => void>(props.onClose);
  // A sheet that has not opened yet draws no modal: on the web each one is a portal, which a pre-rendered page cannot hold.
  const [opened, setOpened] = useState(visible);
  if (visible && !opened) setOpened(true);
  if (!opened) return null;
  return (
    <Modal visible={visible} transparent animationType="none" onDismiss={onDismiss} onRequestClose={() => close.current()}>
      {visible && <SheetSurface {...props} backHandler={close} />}
    </Modal>
  );
}

function SheetSurface({ children, onClose, onBack, label = 'Dismiss', style, onLayout, panelRef, avoidKeyboard, keyboardInset, testID, backHandler }: Omit<BottomSheetProps, 'visible' | 'onDismiss'> & { backHandler: { current: () => void } }) {
  const reduced = useReducedMotion();
  const [progress] = useState(() => new Animated.Value(0));
  const [height, setHeight] = useState(0);
  const closing = useRef(false);
  const started = useRef(false);
  const motion = useRef<Animated.CompositeAnimation | undefined>(undefined);
  const offset = useMemo(() => progress.interpolate({ inputRange: [0, 1], outputRange: [height, 0] }), [height, progress]);
  useOnUnmount(() => motion.current?.stop());

  function measure(event: Parameters<NonNullable<BottomSheetProps['onLayout']>>[0]) {
    const next = event.nativeEvent.layout.height;
    setHeight(next);
    onLayout?.(event);
    if (next <= 0 || started.current || closing.current) return;
    started.current = true;
    motion.current = Animated.timing(progress, { toValue: 1, duration: reduced ? 160 : 300, easing: Easing.bezier(0.32, 0.72, 0, 1), useNativeDriver: Platform.OS !== 'web' });
    motion.current.start();
  }

  const dismiss: Dismiss = (after = onClose) => {
    if (closing.current) return;
    closing.current = true;
    motion.current?.stop();
    motion.current = Animated.timing(progress, { toValue: 0, duration: reduced ? 120 : 200, easing: Easing.out(Easing.cubic), useNativeDriver: Platform.OS !== 'web' });
    motion.current.start(({ finished }) => {
      if (finished) after();
    });
  };

  backHandler.current = onBack ?? (() => dismiss());
  return (
    <KeyboardAvoidingSurface style={[styles.overlay, keyboardInset ? { paddingBottom: keyboardInset } : undefined]} enabled={!!avoidKeyboard} behavior={avoidKeyboard && Platform.OS === 'ios' ? 'padding' : undefined}>
      <Animated.View pointerEvents="none" style={[styles.backdrop, { opacity: progress }]} />
      <Pressable accessibilityRole="button" accessibilityLabel={label} style={StyleSheet.absoluteFill} onPress={() => dismiss()} />
      <Animated.View ref={panelRef as React.Ref<ComponentRef<typeof View>> | undefined} testID={testID} onLayout={measure} style={[style, { transform: [{ translateY: height > 0 ? offset : 10000 }] }]}>
        {children(dismiss) as ReactNode}
      </Animated.View>
    </KeyboardAvoidingSurface>
  );
}

const styles = StyleSheet.create({
  overlay: { flex: 1, justifyContent: 'flex-end' },
  backdrop: { ...StyleSheet.absoluteFill, backgroundColor: 'rgba(0,0,0,0.45)' },
});
