import { useKeyboardFrame } from '@lib/keyboard';
import { useSkinTheme } from '@lib/skin';
import { CompactHeader, FloatingSurface, PlacedText } from '@lib/skin/ui';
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
  leading?: ReactNode;
  trailing?: ReactNode;
} & ({ header: ReactNode; onBack?: never } | { header?: never; onBack: () => void })) {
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
      {onBack ? <CompactHeader onClose={onBack} closeIcon="chevron-left" title={title} leading={leading} trailing={trailing} /> : header}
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
  const colors = useSkinTheme().compact;
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={accessibilityLabel} disabled={disabled} onPress={onPress} testID={testID}
      style={{ opacity: disabled ? 0.45 : 1 }}>
      <FloatingSurface style={styles.button}>
        <PlacedText style={{ color: disabled ? colors.muted : colors.green, fontWeight: '700', fontSize: 16 }}>{label}</PlacedText>
      </FloatingSurface>
    </Pressable>
  );
}

export function CourseMessage({ text, retry }: { text: string; retry?: () => void }) {
  const colors = useSkinTheme().compact;
  return (
    <View style={styles.message}>
      <PlacedText style={{ color: colors.muted, textAlign: 'center' }}>{text}</PlacedText>
      {retry && <CourseButton label="Try again" onPress={retry} />}
    </View>
  );
}

const styles = StyleSheet.create({
  page: { flex: 1 },
  button: { borderRadius: 24, minHeight: 48, justifyContent: 'center', alignItems: 'center', paddingHorizontal: 16 },
  message: { margin: 20, gap: 16 },
});
