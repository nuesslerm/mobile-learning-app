import { ViewerActions } from './image/ViewerActions';
import {
  PanZoomImage,
  type ChatImageProps,
  type ChatImageViewerProps,
} from '@lib/skin';
import X from 'lucide-react-native/dist/esm/icons/x.mjs';
import { useCallback, useRef, useState, type ReactNode } from 'react';
import {
  Animated,
  Easing,
  Image,
  Modal,
  Platform,
  Pressable,
  StyleSheet,
  Text,
  View,
} from 'react-native';
import { useChatPalette } from './chatPalette';
import { useReducedMotionEnabled } from './useReducedMotion';

export function ChatSurface({ children }: { children: ReactNode }) {
  const colors = useChatPalette();
  return (
    <View style={{ flex: 1, backgroundColor: colors.bgBase }}>{children}</View>
  );
}
export function ChatImage({ uri, label, onOpen, unavailable }: ChatImageProps) {
  const colors = useChatPalette();
  const style = [
    styles.thumb,
    { backgroundColor: colors.bgRaised, borderColor: colors.borderSubtle },
  ];
  if (unavailable)
    return <Text style={{ color: colors.textSecondary }}>🖼 {label}</Text>;
  if (!uri) return <View style={style} accessibilityLabel={label} />;
  return (
    <Pressable
      accessibilityRole="imagebutton"
      accessibilityLabel={label}
      accessibilityHint="Opens the image full size"
      style={({ pressed }) => pressed && { opacity: 0.6 }}
      onPress={onOpen}
    >
      <Image source={{ uri }} resizeMode="contain" style={style} />
    </Pressable>
  );
}
export function ChatImageViewer({
  uri,
  label,
  topInset,
  rightInset,
  bottomInset,
  actions,
  onClose,
  testID,
}: ChatImageViewerProps) {
  const colors = useChatPalette();
  const reduced = useReducedMotionEnabled() === true;
  const [shown] = useState(() => new Animated.Value(0));
  const closing = useRef(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const easing = Easing.bezier(0.32, 0.72, 0, 1);
  const motion = useRef<Animated.CompositeAnimation | undefined>(undefined);
  const root = useRef<unknown>(null);
  const bindRoot = useCallback((surface: unknown) => {
    root.current = surface;
    if (!surface) queueMicrotask(() => {
      if (!root.current) motion.current?.stop();
    });
  }, []);

  function animate(toValue: 0 | 1, duration: number, done?: () => void) {
    motion.current?.stop();
    motion.current = Animated.timing(shown, {
      toValue,
      duration,
      easing,
      useNativeDriver: Platform.OS !== 'web',
    });
    motion.current.start(({ finished }) => {
      if (finished) done?.();
    });
  }
  function show() {
    if (!closing.current) animate(1, reduced ? 200 : 250);
  }
  function close() {
    if (closing.current) return;
    closing.current = true;
    animate(0, 200, onClose);
  }
  return (
    <Modal visible transparent animationType="none" onShow={show} onRequestClose={() => menuOpen ? setMenuOpen(false) : close()}>
      <Animated.View
        ref={bindRoot}
        testID={testID}
        style={{ flex: 1, backgroundColor: colors.bgBase, opacity: shown }}
      >
        <Animated.View
          style={{
            flex: 1,
            transform: [
              {
                scale: reduced
                  ? 1
                  : shown.interpolate({
                      inputRange: [0, 1],
                      outputRange: [0.95, 1],
                    }),
              },
            ],
          }}
        >
          <PanZoomImage uri={uri} label={label} />
        </Animated.View>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel="Close image"
          accessibilityElementsHidden={menuOpen}
          importantForAccessibility={menuOpen ? 'no-hide-descendants' : 'auto'}
          onPress={close}
          style={({ pressed }) => [
            styles.close,
            {
              top: topInset + 8,
              right: rightInset + 16,
              backgroundColor: colors.bgRaised,
              opacity: pressed ? 0.6 : 1,
            },
          ]}
        >
          <X size={22} color={colors.textPrimary} strokeWidth={2} />
        </Pressable>
        <ViewerActions actions={actions} topInset={topInset} rightInset={rightInset} bottomInset={bottomInset} open={menuOpen} setOpen={setMenuOpen} />
      </Animated.View>
    </Modal>
  );
}
const styles = StyleSheet.create({
  thumb: {
    width: 200,
    height: 150,
    borderRadius: 16,
    borderWidth: StyleSheet.hairlineWidth,
  },
  close: {
    position: 'absolute',
    width: 44,
    height: 44,
    alignItems: 'center',
    justifyContent: 'center',
    borderRadius: 999,
  },
});
