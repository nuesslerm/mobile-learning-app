import { useKeyboardFrame } from '@lib/keyboard';
import { useSkin, useSkinTheme } from '@lib/skin';
import { router, type Href } from 'expo-router';
import type { ReactNode } from 'react';
import { KeyboardAvoidingView, Platform, Pressable, StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

export function backTo(href: Href) {
  if (router.canGoBack()) router.back();
  else router.replace(href);
}

export function CourseLayout({ title, children, testID, onBack, header, leading, trailing }: {
  title: string;
  children: ReactNode;
  testID: string;
  onBack: () => void;
  header?: ReactNode;
  leading?: ReactNode;
  trailing?: ReactNode;
}) {
  const skin = useSkin();
  const colors = useSkinTheme().compact;
  const { top } = useSafeAreaInsets();
  const keyboard = useKeyboardFrame();
  return (
    <KeyboardAvoidingView behavior={Platform.OS === 'ios' ? 'padding' : undefined}
      style={[styles.page, {
        backgroundColor: colors.background,
        paddingTop: header ? 0 : top,
        paddingBottom: Platform.OS === 'web' ? keyboard.height : 0,
      }]} testID={testID}>
      {header ?? <skin.CompactHeader onClose={onBack} closeIcon="chevron-left" title={title} leading={leading} trailing={trailing} />}
      {children}
    </KeyboardAvoidingView>
  );
}

export function CourseButton({ label, onPress, disabled, testID, accessibilityLabel }: {
  label: string;
  onPress: () => void;
  disabled?: boolean;
  testID?: string;
  accessibilityLabel?: string;
}) {
  const skin = useSkin();
  const colors = useSkinTheme().compact;
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={accessibilityLabel} disabled={disabled} onPress={onPress} testID={testID}
      style={{ opacity: disabled ? 0.45 : 1 }}>
      <skin.FloatingSurface style={styles.button}>
        <skin.PlacedText style={{ color: disabled ? colors.muted : colors.green, fontWeight: '700', fontSize: 16 }}>{label}</skin.PlacedText>
      </skin.FloatingSurface>
    </Pressable>
  );
}

export function CourseMessage({ text, retry }: { text: string; retry?: () => void }) {
  const skin = useSkin();
  const colors = useSkinTheme().compact;
  return (
    <View style={styles.message}>
      <skin.PlacedText style={{ color: colors.muted, textAlign: 'center' }}>{text}</skin.PlacedText>
      {retry && <CourseButton label="Try again" onPress={retry} />}
    </View>
  );
}

const styles = StyleSheet.create({
  page: { flex: 1 },
  button: { borderRadius: 24, minHeight: 48, justifyContent: 'center', alignItems: 'center', paddingHorizontal: 16 },
  message: { margin: 20, gap: 16 },
});
