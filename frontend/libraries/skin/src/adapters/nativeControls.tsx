import { Platform, View, type KeyboardAvoidingViewProps } from 'react-native';
// eslint-disable-next-line no-restricted-imports -- These native controls are used only on native; the web branch uses its own viewport.
import { KeyboardAvoidingView, RefreshControl } from 'react-native';

export function KeyboardAvoidingSurface({ behavior, enabled, keyboardVerticalOffset, contentContainerStyle, ...props }: KeyboardAvoidingViewProps) {
  if (Platform.OS === 'web') return <View {...props} />;
  return <KeyboardAvoidingView {...props} behavior={behavior} enabled={enabled} keyboardVerticalOffset={keyboardVerticalOffset} contentContainerStyle={contentContainerStyle} />;
}

export function nativePullToRefresh(onRefresh: () => void) {
  if (Platform.OS === 'web') return undefined;
  return <RefreshControl refreshing={false} onRefresh={onRefresh} />;
}
